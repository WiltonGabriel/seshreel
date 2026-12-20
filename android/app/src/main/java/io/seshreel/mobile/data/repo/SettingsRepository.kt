package io.seshreel.mobile.data.repo

import android.content.ContentValues
import android.database.sqlite.SQLiteDatabase
import io.seshreel.mobile.data.LocalDb
import io.seshreel.mobile.domain.AppConfig
import io.seshreel.mobile.domain.DefaultPrompts
import io.seshreel.mobile.domain.EditingPreset
import io.seshreel.mobile.domain.ThemePreference
import io.seshreel.mobile.domain.ThumbnailStyle
import io.seshreel.mobile.domain.YoutubePrivacy
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONObject

class SettingsRepository(
    private val db: LocalDb,
    private val onConfigSaved: (AppConfig) -> Unit = {}
) {
    private val _config = MutableStateFlow(loadConfigFromDb())
    val config: StateFlow<AppConfig> = _config.asStateFlow()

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
            SQLiteDatabase.CONFLICT_REPLACE
        )
        _config.value = next
        onConfigSaved(next)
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
}
