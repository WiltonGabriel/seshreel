package io.seshreel.mobile.data.repo

import android.content.ContentValues
import android.database.sqlite.SQLiteDatabase
import io.seshreel.mobile.data.LocalDb
import io.seshreel.mobile.domain.Episode
import io.seshreel.mobile.domain.EpisodeState
import io.seshreel.mobile.domain.UploadProcessingMode
import io.seshreel.mobile.domain.YoutubePrivacy
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

class EpisodesRepository(private val db: LocalDb) {
    private val _episodes = MutableStateFlow(loadEpisodesFromDb())
    val episodes: StateFlow<List<Episode>> = _episodes.asStateFlow()

    fun refreshEpisodes() {
        _episodes.value = loadEpisodesFromDb()
    }

    fun getEpisode(id: String): Episode? = loadEpisodesFromDb().firstOrNull { it.id == id }

    fun deleteEpisode(id: String) {
        db.writableDatabase.delete("episodes", "id = ?", arrayOf(id))
        refreshEpisodes()
    }

    fun upsertEpisode(ep: Episode) {
        val values = ContentValues().apply {
            put("id", ep.id)
            put("project_id", ep.projectId)
            put("project_name", ep.projectName)
            put("episode_number", ep.episodeNumber)
            put("state", ep.state.storageKey)
            put("step_label", ep.stepLabel)
            put("upload_mode", ep.uploadMode.storageKey)
            put("source_path", ep.sourcePath)
            put("output_path", ep.outputPath)
            put("thumbnail_path", ep.thumbnailPath)
            put("duration_secs", ep.durationSecs)
            put("file_size_bytes", ep.fileSizeBytes)
            put("bytes_uploaded", ep.bytesUploaded)
            put("is_short", if (ep.isShort) 1 else 0)
            put("use_ai", if (ep.useAi) 1 else 0)
            put("title", ep.title)
            put("description", ep.description)
            put("user_context", ep.userContext)
            put("thumbnail_headline", ep.thumbnailHeadline)
            put("youtube_video_id", ep.youtubeVideoId)
            put("privacy", ep.privacy.apiValue)
            put("gallery_saved_uri", ep.gallerySavedUri)
            put("error_message", ep.errorMessage)
            put("error_action", ep.errorAction)
            put("created_at", ep.createdAt)
            put("updated_at", System.currentTimeMillis())
        }
        db.writableDatabase.insertWithOnConflict(
            "episodes",
            null,
            values,
            SQLiteDatabase.CONFLICT_REPLACE
        )
        refreshEpisodes()
    }

    /**
     * Marks any episodes left in-flight (Queued/Processing/Uploading) after an OS kill/crash
     * as Failed so the user can cleanly retry them instead of seeing forever-spinning items.
     * Manually paused episodes are preserved.
     */
    fun recoverStaleEpisodes() {
        val stale = loadEpisodesFromDb().filter {
            it.state == EpisodeState.Queued ||
                it.state == EpisodeState.Processing ||
                it.state == EpisodeState.Uploading
        }
        for (ep in stale) {
            upsertEpisode(
                ep.copy(
                    state = EpisodeState.Failed,
                    stepLabel = "Interrompido",
                    errorMessage = "O processo foi interrompido antes de concluir.",
                    errorAction = "Toque em Retentar para continuar."
                )
            )
        }
    }

    private fun loadEpisodesFromDb(): List<Episode> {
        val out = mutableListOf<Episode>()
        val cursor = db.readableDatabase.rawQuery(
            """
            SELECT id, project_id, project_name, episode_number, state, step_label, upload_mode,
                   source_path, output_path, thumbnail_path, duration_secs, file_size_bytes,
                   bytes_uploaded, is_short, use_ai, title, description, user_context,
                   thumbnail_headline, youtube_video_id, privacy, gallery_saved_uri,
                   error_message, error_action, created_at, updated_at
            FROM episodes ORDER BY created_at DESC LIMIT 200
            """.trimIndent(),
            null
        )
        cursor.use { c ->
            while (c.moveToNext()) {
                out.add(
                    Episode(
                        id = c.getString(0),
                        projectId = c.getLong(1),
                        projectName = c.getString(2),
                        episodeNumber = c.getInt(3),
                        state = EpisodeState.fromStorage(c.getString(4)),
                        stepLabel = c.getString(5),
                        uploadMode = UploadProcessingMode.fromStorage(c.getString(6)),
                        sourcePath = c.getString(7),
                        outputPath = c.getStringOrNull(8),
                        thumbnailPath = c.getStringOrNull(9),
                        durationSecs = c.getInt(10),
                        fileSizeBytes = c.getLong(11),
                        bytesUploaded = c.getLong(12),
                        isShort = c.getInt(13) != 0,
                        useAi = c.getInt(14) != 0,
                        title = c.getStringOrNull(15),
                        description = c.getStringOrNull(16),
                        userContext = c.getStringOrNull(17),
                        thumbnailHeadline = c.getStringOrNull(18),
                        youtubeVideoId = c.getStringOrNull(19),
                        privacy = YoutubePrivacy.fromStorage(c.getString(20)),
                        gallerySavedUri = c.getStringOrNull(21),
                        errorMessage = c.getStringOrNull(22),
                        errorAction = c.getStringOrNull(23),
                        createdAt = c.getLong(24),
                        updatedAt = c.getLong(25)
                    )
                )
            }
        }
        return out
    }
}
