package io.seshreel.mobile.pipeline

import android.content.Context
import android.net.Uri
import io.seshreel.mobile.ai.GeminiClient
import io.seshreel.mobile.data.AppRepositories
import io.seshreel.mobile.data.SecretVault
import io.seshreel.mobile.domain.AiMetadata
import io.seshreel.mobile.domain.EditingPreset
import io.seshreel.mobile.domain.Episode
import io.seshreel.mobile.domain.EpisodeState
import io.seshreel.mobile.domain.LogLevel
import io.seshreel.mobile.domain.ThumbnailStyle
import io.seshreel.mobile.domain.UploadOptions
import io.seshreel.mobile.domain.UploadProcessingMode
import io.seshreel.mobile.domain.VideoFormatOverride
import io.seshreel.mobile.media.ThumbnailRenderer
import io.seshreel.mobile.media.VideoEditor
import io.seshreel.mobile.media.VideoInspector
import io.seshreel.mobile.youtube.YoutubeOAuth
import io.seshreel.mobile.youtube.YoutubeOAuthTokens
import io.seshreel.mobile.youtube.YoutubeUploader
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.util.UUID

class VideoPipeline(
    private val context: Context,
    private val repos: AppRepositories,
    private val vault: SecretVault,
    val gemini: GeminiClient = GeminiClient(),
    val youtube: YoutubeUploader = YoutubeUploader()
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val pipelineMutex = kotlinx.coroutines.sync.Mutex()
    private val inFlightIds = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()

    private val importsDir = File(context.filesDir, "imports").apply { mkdirs() }
    private val workDir = File(context.filesDir, "work").apply { mkdirs() }

    fun enqueueVideos(uris: List<Uri>, options: UploadOptions) {
        for (uri in uris) {
            scope.launch {
                pipelineMutex.lock()
                try {
                    runCatching { importAndProcess(uri, options) }
                        .onFailure { err ->
                            repos.log(
                                LogLevel.Error,
                                "upload",
                                "Falha ao importar vídeo: ${err.message}",
                                "import_failed",
                                "Tente escolher o vídeo novamente na galeria."
                            )
                        }
                } finally {
                    pipelineMutex.unlock()
                }
            }
        }
    }

    private suspend fun importAndProcess(uri: Uri, options: UploadOptions) {
        val cfg = repos.config.value
        val project = options.projectId?.let(repos::getProject) ?: repos.getOrCreateDefaultProject()
        val epId = UUID.randomUUID().toString()
        val epNum = repos.incrementEpisodeNumber(project.id)

        val localSource = File(importsDir, "${epId}.mp4")
        copyUriToFile(uri, localSource)

        val customThumbFile = options.customThumbnailUri?.let { thumbUriStr ->
            val target = File(workDir, "${epId}_custom_thumb.jpg")
            runCatching { copyUriToFile(Uri.parse(thumbUriStr), target); target }.getOrNull()
        }

        val probe = VideoInspector.probeFile(localSource)
        val isShort = when (options.videoFormat) {
            VideoFormatOverride.Short -> true
            VideoFormatOverride.Long -> false
            VideoFormatOverride.Auto -> cfg.autoDetectShorts &&
                probe.isShort(cfg.shortMaxDurationSecs, cfg.shortRequireVertical)
        }
        val privacy = options.privacyOverride ?: project.privacyOverride ?: cfg.youtubePrivacy
        val initialTitle = options.customTitle.trim().takeIf { it.isNotEmpty() }

        val ep = Episode(
            id = epId,
            projectId = project.id,
            projectName = project.name,
            episodeNumber = epNum,
            state = EpisodeState.Queued,
            stepLabel = "Preparando vídeo",
            uploadMode = options.uploadMode,
            sourcePath = localSource.absolutePath,
            durationSecs = probe.durationSecs.toInt(),
            fileSizeBytes = localSource.length(),
            isShort = isShort,
            useAi = options.useAi,
            title = initialTitle,
            userContext = options.userContext.trim().takeIf { it.isNotEmpty() },
            privacy = privacy
        )
        repos.upsertEpisode(ep)
        repos.log(
            LogLevel.Info,
            "upload",
            "Vídeo adicionado à fila: ${project.name} #${String.format("%02d", epNum)} (${if (isShort) "Curto" else "Longo"})"
        )

        processEpisode(
            episodeId = epId,
            useAiOverride = options.useAi,
            skipThumbnail = options.skipThumbnail,
            customThumbFile = customThumbFile,
            reviewOverride = options.reviewBeforePublish
        )
    }

    fun retryEpisode(episodeId: String, useAi: Boolean = true) {
        if (!inFlightIds.add(episodeId)) return
        scope.launch {
            try {
                pipelineMutex.lock()
                try {
                    runCatching {
                        processEpisode(
                            episodeId = episodeId,
                            useAiOverride = useAi,
                            skipThumbnail = false,
                            customThumbFile = null,
                            reviewOverride = null
                        )
                    }.onFailure { err ->
                        repos.getEpisode(episodeId)?.let { ep ->
                            failEpisode(ep, err.message ?: "Erro ao reprocessar.", "Tente novamente.")
                        }
                    }
                } finally {
                    pipelineMutex.unlock()
                }
            } finally {
                inFlightIds.remove(episodeId)
            }
        }
    }

    fun approveEpisode(episodeId: String, editedTitle: String, editedDescription: String) {
        if (!inFlightIds.add(episodeId)) return
        scope.launch {
            try {
                pipelineMutex.lock()
                try {
                    val ep = repos.getEpisode(episodeId) ?: return@launch
                    val updated = ep.copy(
                        title = editedTitle.trim().ifEmpty { ep.title },
                        description = editedDescription.trim()
                    )
                    repos.upsertEpisode(updated)
                    runCatching { publishEpisode(updated) }.onFailure { err ->
                        failEpisode(updated, err.message ?: "Erro ao publicar.", "Tente novamente.")
                    }
                } finally {
                    pipelineMutex.unlock()
                }
            } finally {
                inFlightIds.remove(episodeId)
            }
        }
    }

    private suspend fun processEpisode(
        episodeId: String,
        useAiOverride: Boolean,
        skipThumbnail: Boolean,
        customThumbFile: File?,
        reviewOverride: Boolean?
    ) {
        val cfg = repos.config.value
        var ep = repos.getEpisode(episodeId) ?: return
        val project = repos.getProject(ep.projectId) ?: repos.getOrCreateDefaultProject()
        val sourceFile = File(ep.sourcePath)
        if (!sourceFile.exists()) {
            failEpisode(ep, "Arquivo de vídeo não encontrado.", "Selecione o vídeo novamente.")
            return
        }

        val epWork = File(workDir, episodeId).apply { mkdirs() }
        val apiKey = vault.get(SecretVault.KEY_AI_API_KEY)
        val canUseAi = useAiOverride && !apiKey.isNullOrBlank()

        var probe = VideoInspector.probeFile(sourceFile)

        // 1. Optional on-device editing via Media3 Transformer
        val effectivePreset = when (ep.uploadMode) {
            UploadProcessingMode.Ready -> EditingPreset.None
            else -> project.editingPresetOverride ?: cfg.editingPreset
        }

        var workingFile = sourceFile
        if (effectivePreset != EditingPreset.None) {
            ep = ep.copy(state = EpisodeState.Processing, stepLabel = "Editando vídeo")
            repos.upsertEpisode(ep)

            val aiPlan = if (effectivePreset == EditingPreset.AiDirected && canUseAi) {
                val previewFrames = VideoInspector.extractFrames(
                    sourceFile,
                    File(epWork, "plan_frames"),
                    probe.durationSecs,
                    minOf(cfg.frameCount, 6)
                )
                gemini.generateEditPlan(
                    config = cfg,
                    apiKey = apiKey!!,
                    durationSecs = probe.durationSecs,
                    isShort = ep.isShort,
                    userContext = ep.userContext,
                    frameFiles = previewFrames
                ).getOrElse { err ->
                    repos.log(LogLevel.Warn, "ai", "Plano de edição IA falhou: ${err.message}")
                    null
                }
            } else null

            val editedOut = File(epWork, "edited.mp4")
            val outcome = VideoEditor.editVideo(
                context = context,
                sourceFile = sourceFile,
                outputFile = editedOut,
                durationSecs = probe.durationSecs,
                preset = effectivePreset,
                trimEdgeSecs = cfg.trimEdgeSecs,
                aiPlan = aiPlan
            )
            workingFile = outcome.outputFile
            if (outcome.edited) {
                probe = VideoInspector.probeFile(workingFile)
                repos.log(LogLevel.Info, "editor", "Edição concluída: ${outcome.note}")
            } else {
                repos.log(LogLevel.Warn, "editor", outcome.note)
            }
            ep = ep.copy(
                outputPath = workingFile.absolutePath,
                durationSecs = probe.durationSecs.toInt(),
                fileSizeBytes = workingFile.length()
            )
            repos.upsertEpisode(ep)
        } else {
            ep = ep.copy(outputPath = workingFile.absolutePath, fileSizeBytes = workingFile.length())
            repos.upsertEpisode(ep)
        }

        // 2. Frame extraction
        ep = ep.copy(state = EpisodeState.Processing, stepLabel = "Analisando cenas")
        repos.upsertEpisode(ep)
        val frames = VideoInspector.extractFrames(
            workingFile,
            File(epWork, "frames"),
            probe.durationSecs,
            cfg.frameCount
        )

        // 3. AI metadata (title, description, chapters, thumbnail headline)
        val metadata = if (canUseAi && frames.isNotEmpty()) {
            ep = ep.copy(state = EpisodeState.Processing, stepLabel = "Criando título e descrição")
            repos.upsertEpisode(ep)
            gemini.generateMetadata(
                config = cfg,
                apiKey = apiKey!!,
                projectName = project.name,
                epNumber = ep.episodeNumber,
                durationSecs = probe.durationSecs.toInt(),
                isShort = ep.isShort,
                userContext = ep.userContext,
                projectCustomPrompt = project.customAiPrompt,
                frameFiles = frames
            ).getOrElse { err ->
                repos.log(
                    LogLevel.Warn,
                    "ai",
                    "IA indisponível (${err.message}); usando título padrão."
                )
                fallbackMetadata(ep, frames.size)
            }
        } else {
            fallbackMetadata(ep, frames.size)
        }

        val finalTitle = ep.title?.takeIf { it.isNotBlank() } ?: metadata.title
        val finalDesc = buildString {
            append(metadata.description)
            if (metadata.chapters.isNotEmpty() && !metadata.description.contains("00:00")) {
                if (isNotEmpty()) append("\n\n")
                appendLine("Capítulos:")
                metadata.chapters.forEach { appendLine("${it.timestamp} ${it.title}") }
            }
        }.trim()

        // 4. Thumbnail rendering (Custom / AI / Editorial / Clean / Episode)
        val thumbOut = File(epWork, "thumbnail.jpg")
        var thumbPath: String? = null
        if (!skipThumbnail) {
            ep = ep.copy(state = EpisodeState.Processing, stepLabel = "Criando capa")
            repos.upsertEpisode(ep)

            if (customThumbFile != null && customThumbFile.exists()) {
                customThumbFile.copyTo(thumbOut, overwrite = true)
                thumbPath = thumbOut.absolutePath
            } else if (frames.isNotEmpty()) {
                val frameIdx = metadata.thumbnailFrameIndex.coerceIn(0, frames.lastIndex)
                val refFrame = frames[frameIdx]
                val style = project.thumbnailStyleOverride ?: cfg.thumbnailStyle
                val headline = metadata.thumbnailHeadline.ifBlank { finalTitle }

                val aiOk = if (style == ThumbnailStyle.AiGenerated && canUseAi) {
                    gemini.generateAiThumbnail(
                        config = cfg,
                        apiKey = apiKey!!,
                        referenceFrame = refFrame,
                        title = finalTitle,
                        headline = headline,
                        outFile = thumbOut
                    ).onFailure { err ->
                        repos.log(LogLevel.Warn, "ai", "Capa IA falhou (${err.message}); usando Editorial.")
                    }.isSuccess
                } else false

                if (!aiOk) {
                    val ok = ThumbnailRenderer.render(
                        sourceFrame = refFrame,
                        outFile = thumbOut,
                        style = if (style == ThumbnailStyle.AiGenerated) ThumbnailStyle.Editorial else style,
                        headline = headline,
                        sublabel = cfg.editorialSublabel,
                        accentHex = cfg.accentColorHex,
                        episodeNumber = ep.episodeNumber
                    )
                    if (ok) thumbPath = thumbOut.absolutePath
                } else {
                    thumbPath = thumbOut.absolutePath
                }
            }
        }

        ep = ep.copy(
            title = finalTitle,
            description = finalDesc,
            thumbnailHeadline = metadata.thumbnailHeadline,
            thumbnailPath = thumbPath
        )

        val shouldReview = ep.uploadMode != UploadProcessingMode.EditOnly &&
            (reviewOverride ?: cfg.reviewBeforePublish)
        if (shouldReview) {
            ep = ep.copy(state = EpisodeState.AwaitingReview, stepLabel = "Aguardando sua aprovação")
            repos.upsertEpisode(ep)
            repos.log(LogLevel.Info, "pipeline", "Pronto para revisar: $finalTitle")
            return
        }

        repos.upsertEpisode(ep)
        publishEpisode(ep)
    }

    private suspend fun publishEpisode(epInput: Episode) {
        val cfg = repos.config.value
        val project = repos.getProject(epInput.projectId) ?: repos.getOrCreateDefaultProject()
        var ep = epInput
        val videoFile = File(ep.outputPath ?: ep.sourcePath)

        // Edit-only: save cleanly into phone Gallery (Movies/SeshReel)
        if (ep.uploadMode == UploadProcessingMode.EditOnly) {
            ep = ep.copy(state = EpisodeState.Uploading, stepLabel = "Salvando na galeria")
            repos.upsertEpisode(ep)
            val displayName = ep.title ?: "${ep.projectName}_${String.format("%02d", ep.episodeNumber)}"
            val savedUri = VideoEditor.saveVideoToGallery(context, videoFile, displayName)
            if (savedUri != null) {
                ep = ep.copy(
                    state = EpisodeState.Done,
                    stepLabel = "Salvo na galeria",
                    gallerySavedUri = savedUri
                )
                repos.upsertEpisode(ep)
                repos.log(LogLevel.Info, "gallery", "Vídeo salvo na galeria: $displayName")
            } else {
                failEpisode(ep, "Não foi possível salvar na galeria.", "Verifique o espaço livre no celular.")
            }
            return
        }

        // YouTube upload
        val credsJson = vault.get(SecretVault.KEY_YT_CLIENT)
        val tokensJson = vault.get(SecretVault.KEY_YT_TOKENS)
        if (credsJson.isNullOrBlank() || tokensJson.isNullOrBlank()) {
            failEpisode(
                ep,
                "Conta do YouTube não conectada.",
                "Peça para configurar em Ajustes > YouTube."
            )
            return
        }
        val creds = YoutubeOAuth.parseClientCredentials(credsJson)
        var tokens = YoutubeOAuthTokens.fromJson(tokensJson)
        if (creds == null || tokens == null) {
            failEpisode(
                ep,
                "Credenciais do YouTube inválidas.",
                "Refaça a conexão em Ajustes > YouTube."
            )
            return
        }

        if (tokens.isExpired()) {
            val refreshed = YoutubeOAuth.refreshAccessToken(creds, tokens)
            if (refreshed.isFailure) {
                failEpisode(
                    ep,
                    refreshed.exceptionOrNull()?.message ?: "Falha ao renovar sessão Google.",
                    "Reconecte a conta Google em Ajustes > YouTube."
                )
                return
            }
            tokens = refreshed.getOrThrow()
            vault.set(SecretVault.KEY_YT_TOKENS, tokens.toJson())
        }

        val quota = repos.quota.value
        if (quota.usedUnits + 1600 > cfg.youtubeDailyQuotaLimit) {
            failEpisode(
                ep,
                "Limite diário de uploads atingido (${quota.usedUnits}/${cfg.youtubeDailyQuotaLimit}).",
                "A cota do YouTube renova automaticamente amanhã."
            )
            return
        }

        ep = ep.copy(
            state = EpisodeState.Uploading,
            stepLabel = "Enviando para o YouTube",
            bytesUploaded = 0L,
            fileSizeBytes = videoFile.length()
        )
        repos.upsertEpisode(ep)

        val uploadResult = youtube.uploadVideoResumable(
            accessToken = tokens.accessToken,
            videoFile = videoFile,
            titleRaw = ep.title ?: "${ep.projectName} #${String.format("%02d", ep.episodeNumber)}",
            descriptionRaw = ep.description.orEmpty(),
            tagsRaw = listOf(ep.projectName),
            privacy = ep.privacy,
            isShort = ep.isShort,
            shortAutoHashtag = cfg.shortAutoHashtag
        ) { uploaded ->
            ep = ep.copy(bytesUploaded = uploaded)
            repos.upsertEpisode(ep)
        }

        if (uploadResult.isFailure) {
            failEpisode(
                ep,
                uploadResult.exceptionOrNull()?.message ?: "Falha no envio ao YouTube.",
                "Verifique a internet e toque em Retentar."
            )
            return
        }

        val videoId = uploadResult.getOrThrow()
        repos.recordQuota(ep.id, "videos.insert", 1600)

        // Upload thumbnail if available
        val thumbFile = ep.thumbnailPath?.let(::File)?.takeIf { it.exists() }
        if (thumbFile != null) {
            youtube.setThumbnail(tokens.accessToken, videoId, thumbFile)
                .onSuccess { repos.recordQuota(ep.id, "thumbnails.set", 50) }
                .onFailure { err ->
                    repos.log(LogLevel.Warn, "youtube", "Capa não aplicada: ${err.message}")
                }
        }

        // Add to project playlist if enabled
        if (cfg.youtubeAutoPlaylist && project.autoPlaylist) {
            val playlistId = project.youtubePlaylistId ?: youtube.ensurePlaylist(
                tokens.accessToken,
                project.name,
                ep.privacy
            ).getOrNull()?.also { pid ->
                repos.setProjectPlaylistId(project.id, pid)
                repos.recordQuota(ep.id, "playlists.insert", 50)
            }
            if (!playlistId.isNullOrBlank()) {
                youtube.addToPlaylist(tokens.accessToken, playlistId, videoId)
                    .onSuccess { repos.recordQuota(ep.id, "playlistItems.insert", 50) }
            }
        }

        ep = ep.copy(
            state = EpisodeState.Done,
            stepLabel = "Publicado (${ep.privacy.labelPt.substringBefore(" ")})",
            youtubeVideoId = videoId,
            bytesUploaded = videoFile.length(),
            errorMessage = null,
            errorAction = null
        )
        repos.upsertEpisode(ep)
        repos.log(LogLevel.Info, "youtube", "Publicado no YouTube: https://youtu.be/$videoId")
    }

    fun calculateCacheBytes(): Long {
        fun dirSize(dir: File): Long {
            if (!dir.exists()) return 0L
            return dir.walkTopDown().filter { it.isFile }.sumOf { it.length() }
        }
        return dirSize(importsDir) + dirSize(workDir)
    }

    fun cleanupTemporaryFiles(): Long {
        val before = calculateCacheBytes()
        // Never delete source/working files for episodes that are still active, queued, awaiting review, or failed.
        val protectedIds = repos.episodes.value
            .filter { it.state != EpisodeState.Done }
            .map { it.id }
            .toSet()

        importsDir.listFiles()?.forEach { file ->
            val epId = file.nameWithoutExtension
            if (epId !in protectedIds) {
                file.deleteRecursively()
            }
        }
        workDir.listFiles()?.forEach { epDir ->
            if (epDir.name in protectedIds) return@forEach
            // Keep thumbnails so history previews still show nicely.
            epDir.listFiles()?.forEach { f ->
                if (f.name != "thumbnail.jpg") f.deleteRecursively()
            }
        }
        val freed = (before - calculateCacheBytes()).coerceAtLeast(0L)
        repos.log(
            LogLevel.Info,
            "storage",
            "Limpeza concluída: ${String.format("%.1f", freed / (1024.0 * 1024.0))} MB liberados."
        )
        return freed
    }

    private fun failEpisode(ep: Episode, message: String, action: String) {
        repos.upsertEpisode(
            ep.copy(
                state = EpisodeState.Failed,
                stepLabel = "Erro",
                errorMessage = message,
                errorAction = action
            )
        )
        repos.log(LogLevel.Error, "pipeline", message, "pipeline_error", action)
    }

    private fun fallbackMetadata(ep: Episode, frameCount: Int): AiMetadata {
        val title = ep.title?.takeIf { it.isNotBlank() }
            ?: "${ep.projectName} #${String.format("%02d", ep.episodeNumber)}"
        val desc = ep.userContext?.takeIf { it.isNotBlank() }
            ?: "Publicação ${ep.projectName} #${String.format("%02d", ep.episodeNumber)}."
        return AiMetadata(
            title = title,
            description = desc,
            thumbnailFrameIndex = (frameCount / 2).coerceAtLeast(0),
            thumbnailHeadline = ep.projectName.uppercase()
        )
    }

    private suspend fun copyUriToFile(uri: Uri, target: File) = withContext(Dispatchers.IO) {
        target.parentFile?.mkdirs()
        if (uri.scheme == "file" && uri.path != null) {
            File(uri.path!!).copyTo(target, overwrite = true)
            return@withContext
        }
        context.contentResolver.openInputStream(uri)?.use { input ->
            FileOutputStream(target).use { output ->
                input.copyTo(output)
            }
        } ?: throw IllegalStateException("Não foi possível abrir o vídeo selecionado.")
    }
}
