package io.seshreel.mobile.pipeline

import android.content.Context
import io.seshreel.mobile.data.AppRepositories
import io.seshreel.mobile.data.SecretVault
import io.seshreel.mobile.domain.Episode
import io.seshreel.mobile.domain.EpisodeState
import io.seshreel.mobile.domain.LogLevel
import io.seshreel.mobile.domain.UploadProcessingMode
import io.seshreel.mobile.media.VideoEditor
import io.seshreel.mobile.youtube.YoutubeOAuth
import io.seshreel.mobile.youtube.YoutubeOAuthTokens
import io.seshreel.mobile.youtube.YoutubeUploader
import kotlinx.coroutines.CancellationException
import java.io.File

internal class EpisodePublisher(
    private val context: Context,
    private val repos: AppRepositories,
    private val vault: SecretVault,
    private val youtube: YoutubeUploader,
    private val onFail: (Episode, String, String) -> Unit,
    private val isCancelled: (String) -> Boolean = { false }
) {
    private fun checkCancelled(episodeId: String) {
        if (isCancelled(episodeId)) {
            throw CancellationException("Episódio cancelado pelo usuário")
        }
    }

    suspend fun publish(epInput: Episode) {
        checkCancelled(epInput.id)
        val cfg = repos.config.value
        val project = repos.getProject(epInput.projectId) ?: repos.getOrCreateDefaultProject()
        var ep = epInput
        val videoFile = File(ep.outputPath ?: ep.sourcePath)

        // Edit-only: save cleanly into phone Gallery (Movies/SeshReel)
        if (ep.uploadMode == UploadProcessingMode.EditOnly) {
            checkCancelled(ep.id)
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
                onFail(ep, "Não foi possível salvar na galeria.", "Verifique o espaço livre no celular.")
            }
            return
        }

        // YouTube upload (strictly private/unlisted via YoutubePrivacy enum)
        val credsJson = vault.get(SecretVault.KEY_YT_CLIENT)
        val tokensJson = vault.get(SecretVault.KEY_YT_TOKENS)
        if (credsJson.isNullOrBlank() || tokensJson.isNullOrBlank()) {
            onFail(
                ep,
                "Conta do YouTube não conectada.",
                "Peça para configurar em Ajustes > YouTube."
            )
            return
        }
        val creds = YoutubeOAuth.parseClientCredentials(credsJson)
        var tokens = YoutubeOAuthTokens.fromJson(tokensJson)
        if (creds == null || tokens == null) {
            onFail(
                ep,
                "Credenciais do YouTube inválidas.",
                "Refaça a conexão em Ajustes > YouTube."
            )
            return
        }

        if (tokens.isExpired()) {
            val refreshed = YoutubeOAuth.refreshAccessToken(creds, tokens)
            if (refreshed.isFailure) {
                onFail(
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
            onFail(
                ep,
                "Limite diário de uploads atingido (${quota.usedUnits}/${cfg.youtubeDailyQuotaLimit}).",
                "A cota do YouTube renova automaticamente amanhã."
            )
            return
        }

        checkCancelled(ep.id)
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
            checkCancelled(ep.id)
            ep = ep.copy(bytesUploaded = uploaded)
            repos.upsertEpisode(ep)
        }

        if (uploadResult.isFailure) {
            onFail(
                ep,
                uploadResult.exceptionOrNull()?.message ?: "Falha no envio ao YouTube.",
                "Verifique a internet e toque em Retentar."
            )
            return
        }

        val videoId = uploadResult.getOrThrow()
        checkCancelled(ep.id)
        repos.recordQuota(ep.id, "videos.insert", 1600)

        // Upload thumbnail if available
        checkCancelled(ep.id)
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
            checkCancelled(ep.id)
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

        checkCancelled(ep.id)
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
}
