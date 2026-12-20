package io.seshreel.mobile.data

import android.content.ContentValues
import android.database.Cursor
import android.os.Build
import io.seshreel.mobile.BuildConfig
import io.seshreel.mobile.domain.AppConfig
import io.seshreel.mobile.domain.DefaultPrompts
import io.seshreel.mobile.domain.EditingPreset
import io.seshreel.mobile.domain.Episode
import io.seshreel.mobile.domain.EpisodeState
import io.seshreel.mobile.domain.LogEvent
import io.seshreel.mobile.domain.LogLevel
import io.seshreel.mobile.domain.Project
import io.seshreel.mobile.domain.QuotaEntry
import io.seshreel.mobile.domain.QuotaSummary
import io.seshreel.mobile.domain.ThemePreference
import io.seshreel.mobile.domain.ThumbnailStyle
import io.seshreel.mobile.domain.UploadProcessingMode
import io.seshreel.mobile.domain.YoutubePrivacy
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

class AppRepositories(private val db: LocalDb, private val vault: SecretVault) {
    private val _config = MutableStateFlow(loadConfigFromDb())
    val config: StateFlow<AppConfig> = _config.asStateFlow()

    private val _projects = MutableStateFlow(loadProjectsFromDb())
    val projects: StateFlow<List<Project>> = _projects.asStateFlow()

    private val _episodes = MutableStateFlow(loadEpisodesFromDb())
    val episodes: StateFlow<List<Episode>> = _episodes.asStateFlow()

    private val _logs = MutableStateFlow(loadLogsFromDb())
    val logs: StateFlow<List<LogEvent>> = _logs.asStateFlow()

    private val _quota = MutableStateFlow(loadQuotaFromDb(_config.value.youtubeDailyQuotaLimit))
    val quota: StateFlow<QuotaSummary> = _quota.asStateFlow()

    fun saveConfig(next: AppConfig) {
        val json = JSONObject().apply {
            put("wizardCompleted", next.wizardCompleted)
            put("theme", next.theme.storageKey)
            put("youtubePrivacy", next.youtubePrivacy.apiValue)
            put("youtubeDailyQuotaLimit", next.youtubeDailyQuotaLimit.coerceIn(1000, 10000))
            put("youtubeAutoPlaylist", next.youtubeAutoPlaylist)
            put("geminiModel", next.geminiModel.trim().ifEmpty { "gemini-2.5-flash" })
            put("geminiImageModel", next.geminiImageModel.trim().ifEmpty { "gemini-2.5-flash-image" })
            put("frameCount", next.frameCount.coerceIn(3, 16))
            put("editingPreset", next.editingPreset.storageKey)
            put("trimEdgeSecs", next.trimEdgeSecs.toDouble())
            put("autoDetectShorts", next.autoDetectShorts)
            put("shortMaxDurationSecs", next.shortMaxDurationSecs.coerceIn(15, 300))
            put("shortRequireVertical", next.shortRequireVertical)
            put("shortAutoHashtag", next.shortAutoHashtag)
            put("thumbnailStyle", next.thumbnailStyle.storageKey)
            put("accentColorHex", next.accentColorHex)
            put("editorialSublabel", next.editorialSublabel)
            put("reviewBeforePublish", next.reviewBeforePublish)
            put("metadataPrompt", next.metadataPrompt)
            put("editPrompt", next.editPrompt)
            put("thumbnailPrompt", next.thumbnailPrompt)
        }
        val values = ContentValues().apply {
            put("key", "app_config")
            put("value_json", json.toString())
        }
        db.writableDatabase.insertWithOnConflict(
            "settings",
            null,
            values,
            android.database.sqlite.SQLiteDatabase.CONFLICT_REPLACE
        )
        _config.value = next
        refreshQuota()
    }

    private fun loadConfigFromDb(): AppConfig {
        val cursor = db.readableDatabase.rawQuery(
            "SELECT value_json FROM settings WHERE key = 'app_config'",
            null
        )
        return cursor.use { c ->
            if (!c.moveToFirst()) return AppConfig()
            runCatching {
                val obj = JSONObject(c.getString(0))
                AppConfig(
                    wizardCompleted = obj.optBoolean("wizardCompleted", false),
                    theme = ThemePreference.fromStorage(obj.optString("theme", "dark")),
                    youtubePrivacy = YoutubePrivacy.fromStorage(obj.optString("youtubePrivacy", "private")),
                    youtubeDailyQuotaLimit = obj.optInt("youtubeDailyQuotaLimit", 8400).coerceIn(1000, 10000),
                    youtubeAutoPlaylist = obj.optBoolean("youtubeAutoPlaylist", true),
                    geminiModel = obj.optString("geminiModel", "gemini-2.5-flash"),
                    geminiImageModel = obj.optString("geminiImageModel", "gemini-2.5-flash-image"),
                    frameCount = obj.optInt("frameCount", 8).coerceIn(3, 16),
                    editingPreset = EditingPreset.fromStorage(obj.optString("editingPreset", "basic")),
                    trimEdgeSecs = obj.optDouble("trimEdgeSecs", 0.6).toFloat(),
                    autoDetectShorts = obj.optBoolean("autoDetectShorts", true),
                    shortMaxDurationSecs = obj.optInt("shortMaxDurationSecs", 180),
                    shortRequireVertical = obj.optBoolean("shortRequireVertical", true),
                    shortAutoHashtag = obj.optBoolean("shortAutoHashtag", true),
                    thumbnailStyle = ThumbnailStyle.fromStorage(obj.optString("thumbnailStyle", "editorial")),
                    accentColorHex = obj.optString("accentColorHex", "#1E3A8A"),
                    editorialSublabel = obj.optString("editorialSublabel", "PRESTAÇÃO DE CONTAS"),
                    reviewBeforePublish = obj.optBoolean("reviewBeforePublish", false),
                    metadataPrompt = obj.optString("metadataPrompt", DefaultPrompts.METADATA_PROMPT),
                    editPrompt = obj.optString("editPrompt", DefaultPrompts.EDIT_PROMPT),
                    thumbnailPrompt = obj.optString("thumbnailPrompt", DefaultPrompts.THUMBNAIL_PROMPT)
                )
            }.getOrDefault(AppConfig())
        }
    }

    // ---- Projects ----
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

    /**
     * Marks any episodes left in-flight (Queued/Processing/Uploading) after an OS kill/crash
     * as Failed so the user can cleanly retry them instead of seeing forever-spinning items.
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

    // ---- Episodes ----
    fun refreshEpisodes() {
        _episodes.value = loadEpisodesFromDb()
    }

    fun getEpisode(id: String): Episode? = loadEpisodesFromDb().firstOrNull { it.id == id }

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
            android.database.sqlite.SQLiteDatabase.CONFLICT_REPLACE
        )
        refreshEpisodes()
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

    // ---- Quota ----
    fun recordQuota(episodeId: String?, operation: String, units: Int) {
        val values = ContentValues().apply {
            put("quota_date", todayPtDate())
            put("episode_id", episodeId)
            put("operation", operation)
            put("units", units)
            put("created_at", System.currentTimeMillis())
        }
        db.writableDatabase.insert("quota_ledger", null, values)
        refreshQuota()
    }

    fun refreshQuota() {
        _quota.value = loadQuotaFromDb(_config.value.youtubeDailyQuotaLimit)
    }

    private fun loadQuotaFromDb(dailyLimit: Int): QuotaSummary {
        val date = todayPtDate()
        val entries = mutableListOf<QuotaEntry>()
        var used = 0
        val cursor = db.readableDatabase.rawQuery(
            "SELECT id, quota_date, episode_id, operation, units, created_at FROM quota_ledger WHERE quota_date = ? ORDER BY id DESC LIMIT 100",
            arrayOf(date)
        )
        cursor.use { c ->
            while (c.moveToNext()) {
                val units = c.getInt(4)
                used += units
                entries.add(
                    QuotaEntry(
                        id = c.getLong(0),
                        quotaDate = c.getString(1),
                        episodeId = c.getStringOrNull(2),
                        operation = c.getString(3),
                        units = units,
                        createdAt = c.getLong(5)
                    )
                )
            }
        }
        return QuotaSummary(date = date, usedUnits = used, dailyLimit = dailyLimit, entries = entries)
    }

    // ---- Logs ----
    fun log(
        level: LogLevel,
        module: String,
        message: String,
        errorCode: String? = null,
        suggestedAction: String? = null
    ) {
        android.util.Log.d("SeshReel", "[${level.storageKey}/$module] $message")
        val values = ContentValues().apply {
            put("level", level.storageKey)
            put("module", module)
            put("message", message)
            put("error_code", errorCode)
            put("suggested_action", suggestedAction)
            put("timestamp", System.currentTimeMillis())
        }
        db.writableDatabase.insert("event_logs", null, values)
        _logs.value = loadLogsFromDb()
    }

    fun clearLogs() {
        db.writableDatabase.delete("event_logs", null, null)
        _logs.value = emptyList()
    }

    private fun loadLogsFromDb(): List<LogEvent> {
        val out = mutableListOf<LogEvent>()
        val cursor = db.readableDatabase.rawQuery(
            "SELECT id, level, module, message, error_code, suggested_action, timestamp FROM event_logs ORDER BY id DESC LIMIT 250",
            null
        )
        cursor.use { c ->
            while (c.moveToNext()) {
                out.add(
                    LogEvent(
                        id = c.getLong(0),
                        level = LogLevel.fromStorage(c.getString(1)),
                        module = c.getString(2),
                        message = c.getString(3),
                        errorCode = c.getStringOrNull(4),
                        suggestedAction = c.getStringOrNull(5),
                        timestamp = c.getLong(6)
                    )
                )
            }
        }
        return out
    }

    fun exportDiagnosticsText(): String {
        val cfg = _config.value
        val fmt = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US)
        val sb = StringBuilder()
        sb.appendLine("=== SeshReel Mobile Diagnostics ===")
        sb.appendLine("Version: ${BuildConfig.VERSION_NAME}")
        sb.appendLine("Device: ${Build.MANUFACTURER} ${Build.MODEL} (Android ${Build.VERSION.RELEASE} / SDK ${Build.VERSION.SDK_INT})")
        sb.appendLine("Exported: ${fmt.format(Date())}")
        sb.appendLine("YouTube Privacy: ${cfg.youtubePrivacy.apiValue} | Quota Limit: ${cfg.youtubeDailyQuotaLimit}")
        sb.appendLine("Gemini Model: ${cfg.geminiModel} | Editing: ${cfg.editingPreset.storageKey} | Thumbnail: ${cfg.thumbnailStyle.storageKey}")
        sb.appendLine("Secrets configured (names only): ${vault.configuredNames().joinToString(", ").ifEmpty { "none" }}")
        sb.appendLine()
        sb.appendLine("--- Recent Logs (${_logs.value.size}) ---")
        for (ev in _logs.value.take(100)) {
            val code = ev.errorCode?.let { " ($it)" } ?: ""
            sb.appendLine("[${fmt.format(Date(ev.timestamp))}] ${ev.level.labelPt} [${ev.module}]$code ${ev.message}")
            if (!ev.suggestedAction.isNullOrBlank()) {
                sb.appendLine("  -> Ação: ${ev.suggestedAction}")
            }
        }
        return sb.toString()
    }

    companion object {
        // YouTube Data API quota resets at midnight Pacific Time.
        fun todayPtDate(): String {
            val fmt = SimpleDateFormat("yyyy-MM-dd", Locale.US)
            fmt.timeZone = TimeZone.getTimeZone("America/Los_Angeles")
            return fmt.format(Date())
        }
    }
}

private fun Cursor.getStringOrNull(index: Int): String? = if (isNull(index)) null else getString(index)
