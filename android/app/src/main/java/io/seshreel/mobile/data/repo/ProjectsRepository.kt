package io.seshreel.mobile.data.repo

import android.content.ContentValues
import io.seshreel.mobile.data.LocalDb
import io.seshreel.mobile.domain.EditingPreset
import io.seshreel.mobile.domain.Project
import io.seshreel.mobile.domain.ThumbnailStyle
import io.seshreel.mobile.domain.YoutubePrivacy
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

class ProjectsRepository(private val db: LocalDb) {
    private val _projects = MutableStateFlow(loadProjectsFromDb())
    val projects: StateFlow<List<Project>> = _projects.asStateFlow()

    fun refreshProjects() {
        _projects.value = loadProjectsFromDb()
    }

    fun getOrCreateDefaultProject(): Project {
        val list = loadProjectsFromDb()
        if (list.isNotEmpty()) return list.first()
        val id = createProject("Publicações", autoPlaylist = true)
        return getProject(id)!!
    }

    fun getProject(id: Long): Project? = loadProjectsFromDb().firstOrNull { it.id == id }

    fun createProject(
        name: String,
        autoPlaylist: Boolean = true,
        customAiPrompt: String? = null,
        editingPresetOverride: EditingPreset? = null,
        thumbnailStyleOverride: ThumbnailStyle? = null,
        privacyOverride: YoutubePrivacy? = null
    ): Long {
        val values = ContentValues().apply {
            put("name", name.trim().ifEmpty { "Publicações" })
            put("auto_playlist", if (autoPlaylist) 1 else 0)
            put("next_episode_number", 1)
            put("custom_ai_prompt", customAiPrompt?.trim()?.takeIf { it.isNotEmpty() })
            put("editing_preset_override", editingPresetOverride?.storageKey)
            put("thumbnail_style_override", thumbnailStyleOverride?.storageKey)
            put("privacy_override", privacyOverride?.apiValue)
            put("created_at", System.currentTimeMillis())
        }
        val id = db.writableDatabase.insert("projects", null, values)
        refreshProjects()
        return id
    }

    fun updateProject(project: Project) {
        val values = ContentValues().apply {
            put("name", project.name.trim())
            put("youtube_playlist_id", project.youtubePlaylistId)
            put("auto_playlist", if (project.autoPlaylist) 1 else 0)
            put("next_episode_number", project.nextEpisodeNumber.coerceAtLeast(1))
            put("custom_ai_prompt", project.customAiPrompt?.trim()?.takeIf { it.isNotEmpty() })
            put("editing_preset_override", project.editingPresetOverride?.storageKey)
            put("thumbnail_style_override", project.thumbnailStyleOverride?.storageKey)
            put("privacy_override", project.privacyOverride?.apiValue)
        }
        db.writableDatabase.update("projects", values, "id = ?", arrayOf(project.id.toString()))
        refreshProjects()
    }

    fun deleteProject(id: Long) {
        db.writableDatabase.delete("projects", "id = ?", arrayOf(id.toString()))
        refreshProjects()
    }

    @Synchronized
    fun incrementEpisodeNumber(projectId: Long): Int {
        val dbWrite = db.writableDatabase
        dbWrite.beginTransaction()
        try {
            val project = getProject(projectId) ?: getOrCreateDefaultProject()
            val current = project.nextEpisodeNumber
            val values = ContentValues().apply {
                put("next_episode_number", current + 1)
            }
            dbWrite.update("projects", values, "id = ?", arrayOf(project.id.toString()))
            dbWrite.setTransactionSuccessful()
            refreshProjects()
            return current
        } finally {
            dbWrite.endTransaction()
        }
    }

    fun setProjectPlaylistId(projectId: Long, playlistId: String) {
        val values = ContentValues().apply { put("youtube_playlist_id", playlistId) }
        db.writableDatabase.update("projects", values, "id = ?", arrayOf(projectId.toString()))
        refreshProjects()
    }

    private fun loadProjectsFromDb(): List<Project> {
        val out = mutableListOf<Project>()
        val cursor = db.readableDatabase.rawQuery(
            "SELECT id, name, youtube_playlist_id, auto_playlist, next_episode_number, custom_ai_prompt, editing_preset_override, thumbnail_style_override, privacy_override, created_at FROM projects ORDER BY id ASC",
            null
        )
        cursor.use { c ->
            while (c.moveToNext()) {
                out.add(
                    Project(
                        id = c.getLong(0),
                        name = c.getString(1),
                        youtubePlaylistId = c.getStringOrNull(2),
                        autoPlaylist = c.getInt(3) != 0,
                        nextEpisodeNumber = c.getInt(4),
                        customAiPrompt = c.getStringOrNull(5),
                        editingPresetOverride = c.getStringOrNull(6)?.let(EditingPreset::fromStorage),
                        thumbnailStyleOverride = c.getStringOrNull(7)?.let(ThumbnailStyle::fromStorage),
                        privacyOverride = c.getStringOrNull(8)?.let(YoutubePrivacy::fromStorage),
                        createdAt = c.getLong(9)
                    )
                )
            }
        }
        return out
    }
}
