package io.seshreel.mobile.pipeline

import android.content.Context
import io.seshreel.mobile.ai.GeminiClient
import io.seshreel.mobile.data.AppRepositories
import io.seshreel.mobile.data.SecretVault
import io.seshreel.mobile.domain.AiMetadata
import io.seshreel.mobile.domain.EditingPreset
import io.seshreel.mobile.domain.Episode
import io.seshreel.mobile.domain.EpisodeState
import io.seshreel.mobile.domain.LogLevel
import io.seshreel.mobile.domain.ThumbnailStyle
import io.seshreel.mobile.domain.UploadProcessingMode
import io.seshreel.mobile.media.ThumbnailRenderer
import io.seshreel.mobile.media.VideoEditor
import io.seshreel.mobile.media.VideoInspector
import kotlinx.coroutines.CancellationException
import java.io.File

internal data class ProcessOutcome(
    val episode: Episode,
    val awaitingReview: Boolean
)

internal class EpisodeProcessor(
    private val context: Context,
    private val repos: AppRepositories,
    private val vault: SecretVault,
    private val gemini: GeminiClient,
    private val workDir: File,
    private val onFail: (Episode, String, String) -> Unit,
    private val isCancelled: (String) -> Boolean = { false }
) {
    private fun checkCancelled(episodeId: String) {
        if (isCancelled(episodeId)) {
            throw CancellationException("Episódio cancelado pelo usuário")
        }
    }

    suspend fun process(
        episodeId: String,
        useAiOverride: Boolean,
        skipThumbnail: Boolean,
        customThumbFile: File?,
        reviewOverride: Boolean?
    ): ProcessOutcome? {
        checkCancelled(episodeId)
        val cfg = repos.config.value
        var ep = repos.getEpisode(episodeId) ?: return null
        val project = repos.getProject(ep.projectId) ?: repos.getOrCreateDefaultProject()
        val sourceFile = File(ep.sourcePath)
        if (!sourceFile.exists()) {
            onFail(ep, "Arquivo de vídeo não encontrado.", "Selecione o vídeo novamente.")
            return null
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
        var skipRecommendedReason: String? = null
        if (effectivePreset != EditingPreset.None) {
            checkCancelled(episodeId)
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
                    frameFiles = previewFrames,
                    episodeId = episodeId
                ).getOrElse { err ->
                    repos.log(LogLevel.Warn, "ai", "Plano de edição IA falhou: ${err.message}")
                    null
                }
            } else null

            if (aiPlan?.skipRecommended == true) {
                skipRecommendedReason = aiPlan.skipReason ?: "IA recomendou revisar antes de publicar"
            }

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
            checkCancelled(episodeId)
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
        checkCancelled(episodeId)
        ep = ep.copy(state = EpisodeState.Processing, stepLabel = "Analisando cenas")
        repos.upsertEpisode(ep)
        val frames = VideoInspector.extractFrames(
            workingFile,
            File(epWork, "frames"),
            probe.durationSecs,
            cfg.frameCount
        )

        // 3. AI metadata (title, description, chapters, thumbnail headline)
        checkCancelled(episodeId)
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
                frameFiles = frames,
                episodeId = episodeId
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
        checkCancelled(episodeId)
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
                        outFile = thumbOut,
                        episodeId = episodeId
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

        checkCancelled(episodeId)
        val isTooShort = ep.uploadMode != UploadProcessingMode.Ready &&
            ep.uploadMode != UploadProcessingMode.EditOnly &&
            probe.durationSecs < 5.0
        val forceReviewReason = when {
            isTooShort -> "Vídeo muito curto (< 5s) - revise antes de publicar"
            skipRecommendedReason != null -> skipRecommendedReason
            else -> null
        }
        val shouldReview = ep.uploadMode != UploadProcessingMode.EditOnly &&
            (forceReviewReason != null || (reviewOverride ?: cfg.reviewBeforePublish))
        if (shouldReview) {
            ep = ep.copy(
                state = EpisodeState.AwaitingReview,
                stepLabel = forceReviewReason ?: "Aguardando sua aprovação"
            )
            repos.upsertEpisode(ep)
            repos.log(LogLevel.Info, "pipeline", "Pronto para revisar: $finalTitle")
            return ProcessOutcome(ep, awaitingReview = true)
        }

        repos.upsertEpisode(ep)
        return ProcessOutcome(ep, awaitingReview = false)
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
}
