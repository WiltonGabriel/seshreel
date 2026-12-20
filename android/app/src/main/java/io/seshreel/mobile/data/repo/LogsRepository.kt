package io.seshreel.mobile.data.repo

import android.content.ContentValues
import android.os.Build
import io.seshreel.mobile.BuildConfig
import io.seshreel.mobile.data.LocalDb
import io.seshreel.mobile.data.SecretVault
import io.seshreel.mobile.domain.AppConfig
import io.seshreel.mobile.domain.LogEvent
import io.seshreel.mobile.domain.LogLevel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class LogsRepository(
    private val db: LocalDb,
    private val vault: SecretVault
) {
    private val _logs = MutableStateFlow(loadLogsFromDb())
    val logs: StateFlow<List<LogEvent>> = _logs.asStateFlow()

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

    fun exportDiagnosticsText(cfg: AppConfig): String {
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
}
