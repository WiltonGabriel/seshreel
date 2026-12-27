package io.seshreel.mobile.pipeline

import android.content.Context
import android.net.Uri
import io.seshreel.mobile.ai.GeminiClient
import io.seshreel.mobile.data.AppRepositories
import io.seshreel.mobile.data.SecretVault
import io.seshreel.mobile.domain.Episode
import io.seshreel.mobile.domain.EpisodeState
import io.seshreel.mobile.domain.LogLevel
import io.seshreel.mobile.domain.UploadOptions
import io.seshreel.mobile.domain.VideoFormatOverride
import io.seshreel.mobile.media.VideoInspector
import io.seshreel.mobile.youtube.YoutubeUploader
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

class VideoPipeline(
    private val context: Context,
    private val repos: AppRepositories,
    private val vault: SecretVault,
    val gemini: GeminiClient = GeminiClient(),
    val youtube: YoutubeUploader = YoutubeUploader()
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val pipelineMutex = Mutex()
    private val inFlightIds = ConcurrentHashMap.newKeySet<String>()
    private val activeJobs = ConcurrentHashMap<String, Job>()
    private val cancelledIds = ConcurrentHashMap.newKeySet<String>()
    private val pausedIds = ConcurrentHashMap.newKeySet<String>()

    private val importsDir = File(context.filesDir, "imports").apply { mkdirs() }
    private val workDir = File(context.filesDir, "work").apply { mkdirs() }

    init {
        gemini.onUsageRecorded = { epId, model, op, usage, status, errMsg ->
            repos.recordAiUsage(
                episodeId = epId,
                model = model,
                operation = op,
                inputTokens = usage?.inputTokens ?: 0L,
                outputTokens = usage?.outputTokens ?: 0L,
                totalTokens = usage?.totalTokens ?: 0L,
                status = status,
                errorMessage = errMsg
            )
        }
    }

    private val processor = EpisodeProcessor(
        context = context,
        repos = repos,
        vault = vault,
        gemini = gemini,
        workDir = workDir,
        onFail = ::failEpisode,
        isCancelled = { id -> id in cancelledIds || id in pausedIds }
    )
    private val publisher = EpisodePublisher(
        context = context,
        repos = repos,
        vault = vault,
        youtube = youtube,
        onFail = ::failEpisode,
        isCancelled = { id -> id in cancelledIds || id in pausedIds }
    )

    fun enqueueVideos(uris: List<Uri>, options: UploadOptions) {
        for (uri in uris) {
            val epId = UUID.randomUUID().toString()
            val job = scope.launch {
                pipelineMutex.lock()
                try {
                    if (epId in cancelledIds) return@launch
                    importAndProcess(epId, uri, options)
                } catch (_: CancellationException) {
                    if (epId !in pausedIds) {
                        File(workDir, epId).deleteRecursively()
                    }
                } catch (err: Throwable) {
                    repos.log(
                        LogLevel.Error,
                        "upload",
                        "Falha ao importar vídeo: ${err.message}",
                        "import_failed",
                        "Tente escolher o vídeo novamente na galeria."
                    )
                } finally {
                    activeJobs.remove(epId)
                    cancelledIds.remove(epId)
                    pipelineMutex.unlock()
                }
            }
            activeJobs[epId] = job
        }
    }

    private suspend fun importAndProcess(epId: String, uri: Uri, options: UploadOptions) {
        val cfg = repos.config.value
        val project = options.projectId?.let(repos::getProject) ?: repos.getOrCreateDefaultProject()
        val epNum = repos.incrementEpisodeNumber(project.id)

        val localSource = File(importsDir, "$epId.mp4")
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

        val outcome = processor.process(
            episodeId = epId,
            useAiOverride = options.useAi,
            skipThumbnail = options.skipThumbnail,
            customThumbFile = customThumbFile,
            reviewOverride = options.reviewBeforePublish
        ) ?: return
        if (!outcome.awaitingReview) {
            publisher.publish(outcome.episode)
        }
    }

    fun retryEpisode(episodeId: String, useAi: Boolean = true) {
        if (!inFlightIds.add(episodeId)) return
        cancelledIds.remove(episodeId)
        pausedIds.remove(episodeId)
        val job = scope.launch {
            try {
                pipelineMutex.lock()
                try {
                    if (episodeId in cancelledIds || episodeId in pausedIds) return@launch
                    val outcome = processor.process(
                        episodeId = episodeId,
                        useAiOverride = useAi,
                        skipThumbnail = false,
                        customThumbFile = null,
                        reviewOverride = null
                    )
                    if (outcome != null && !outcome.awaitingReview) {
                        publisher.publish(outcome.episode)
                    }
                } catch (_: CancellationException) {
                    if (episodeId !in pausedIds) {
                        File(workDir, episodeId).deleteRecursively()
                    }
                } catch (err: Throwable) {
                    if (episodeId !in cancelledIds && episodeId !in pausedIds) {
                        repos.getEpisode(episodeId)?.let { ep ->
                            failEpisode(ep, err.message ?: "Erro ao reprocessar.", "Tente novamente.")
                        }
                    }
                } finally {
                    pipelineMutex.unlock()
                }
            } finally {
                activeJobs.remove(episodeId)
                cancelledIds.remove(episodeId)
                inFlightIds.remove(episodeId)
            }
        }
        activeJobs[episodeId] = job
    }

    fun togglePause(episodeId: String) {
        val ep = repos.getEpisode(episodeId) ?: return
        if (ep.state == EpisodeState.Paused || episodeId in pausedIds) {
            pausedIds.remove(episodeId)
            repos.upsertEpisode(ep.copy(state = EpisodeState.Queued, stepLabel = "Retomando"))
            retryEpisode(episodeId, useAi = ep.useAi)
            repos.log(LogLevel.Info, "pipeline", "Episódio retomado na fila.")
        } else {
            pausedIds.add(episodeId)
            activeJobs.remove(episodeId)?.cancel()
            repos.upsertEpisode(
                ep.copy(
                    state = EpisodeState.Paused,
                    stepLabel = "Pausado pelo usuário"
                )
            )
            repos.log(LogLevel.Info, "pipeline", "Episódio pausado na fila.")
        }
    }

    fun approveEpisode(episodeId: String, editedTitle: String, editedDescription: String) {
        if (!inFlightIds.add(episodeId)) return
        cancelledIds.remove(episodeId)
        val job = scope.launch {
            try {
                pipelineMutex.lock()
                try {
                    if (episodeId in cancelledIds) return@launch
                    val ep = repos.getEpisode(episodeId) ?: return@launch
                    val updated = ep.copy(
                        title = editedTitle.trim().ifEmpty { ep.title },
                        description = editedDescription.trim()
                    )
                    repos.upsertEpisode(updated)
                    publisher.publish(updated)
                } catch (_: CancellationException) {
                    File(workDir, episodeId).deleteRecursively()
                } catch (err: Throwable) {
                    if (episodeId !in cancelledIds) {
                        repos.getEpisode(episodeId)?.let { ep ->
                            failEpisode(ep, err.message ?: "Erro ao publicar.", "Tente novamente.")
                        }
                    }
                } finally {
                    pipelineMutex.unlock()
                }
            } finally {
                activeJobs.remove(episodeId)
                cancelledIds.remove(episodeId)
                inFlightIds.remove(episodeId)
            }
        }
        activeJobs[episodeId] = job
    }

    fun cancelEpisode(episodeId: String, deleteFiles: Boolean) {
        pausedIds.remove(episodeId)
        cancelledIds.add(episodeId)
        activeJobs.remove(episodeId)?.cancel()
        val ep = repos.getEpisode(episodeId)
        repos.deleteEpisode(episodeId)
        File(workDir, episodeId).deleteRecursively()
        if (deleteFiles) {
            ep?.sourcePath?.let(::File)?.delete()
            ep?.outputPath?.let(::File)?.delete()
            File(importsDir, "$episodeId.mp4").delete()
        }
        repos.log(
            LogLevel.Info,
            "pipeline",
            "Episódio cancelado na fila (arquivos removidos: $deleteFiles)."
        )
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
