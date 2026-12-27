package io.seshreel.mobile.data.repo

import android.content.ContentValues
import io.seshreel.mobile.data.LocalDb
import io.seshreel.mobile.domain.AiQuotaSummary
import io.seshreel.mobile.domain.QuotaEntry
import io.seshreel.mobile.domain.QuotaSummary
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

class QuotaRepository(
    private val db: LocalDb,
    private val dailyLimitProvider: () -> Int,
    private val activeModelProvider: () -> String = { "gemini-2.5-flash" }
) {
    private val _quota = MutableStateFlow(loadQuotaFromDb(dailyLimitProvider()))
    val quota: StateFlow<QuotaSummary> = _quota.asStateFlow()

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

    fun recordAiUsage(
        episodeId: String?,
        model: String,
        operation: String,
        inputTokens: Long,
        outputTokens: Long,
        totalTokens: Long,
        status: String = "ok",
        errorMessage: String? = null
    ) {
        val computedTotal = if (totalTokens > 0L) totalTokens else (inputTokens + outputTokens)
        val values = ContentValues().apply {
            put("usage_date", todayLocalDate())
            put("model", model)
            put("operation", operation)
            put("episode_id", episodeId)
            put("input_tokens", inputTokens)
            put("output_tokens", outputTokens)
            put("total_tokens", computedTotal)
            put("status", status)
            put("error_message", errorMessage)
            put("created_at", System.currentTimeMillis())
        }
        db.writableDatabase.insert("ai_usage_ledger", null, values)
        refreshQuota()
    }

    fun refreshQuota() {
        _quota.value = loadQuotaFromDb(dailyLimitProvider())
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
        return QuotaSummary(
            date = date,
            usedUnits = used,
            dailyLimit = dailyLimit,
            entries = entries,
            ai = loadAiSummaryFromDb()
        )
    }

    private data class DailyAiStats(
        val requests: Int,
        val inputTokens: Long,
        val outputTokens: Long,
        val totalTokens: Long,
        val quotaErrors: Int
    )

    private fun loadAiSummaryFromDb(): AiQuotaSummary {
        val date = todayLocalDate()
        val stats = db.readableDatabase.rawQuery(
            """
            SELECT COUNT(*),
                   COALESCE(SUM(input_tokens), 0),
                   COALESCE(SUM(output_tokens), 0),
                   COALESCE(SUM(total_tokens), 0),
                   COALESCE(SUM(CASE WHEN status = 'quota_exceeded' THEN 1 ELSE 0 END), 0)
            FROM ai_usage_ledger WHERE usage_date = ?
            """.trimIndent(),
            arrayOf(date)
        ).use { c ->
            if (c.moveToFirst()) {
                DailyAiStats(
                    requests = c.getInt(0),
                    inputTokens = c.getLong(1),
                    outputTokens = c.getLong(2),
                    totalTokens = c.getLong(3),
                    quotaErrors = c.getInt(4)
                )
            } else {
                DailyAiStats(0, 0L, 0L, 0L, 0)
            }
        }

        val totalAllTime = db.readableDatabase.rawQuery(
            "SELECT COALESCE(SUM(total_tokens), 0) FROM ai_usage_ledger",
            null
        ).use { c ->
            if (c.moveToFirst()) c.getLong(0) else 0L
        }

        val lastQuotaErr = db.readableDatabase.rawQuery(
            "SELECT error_message FROM ai_usage_ledger WHERE usage_date = ? AND status = 'quota_exceeded' ORDER BY id DESC LIMIT 1",
            arrayOf(date)
        ).use { c ->
            if (c.moveToFirst()) c.getStringOrNull(0) else null
        }

        return AiQuotaSummary(
            date = date,
            activeModel = activeModelProvider(),
            requestsToday = stats.requests,
            inputTokensToday = stats.inputTokens,
            outputTokensToday = stats.outputTokens,
            totalTokensToday = stats.totalTokens,
            totalTokensAllTime = totalAllTime,
            quotaExhausted = stats.quotaErrors > 0,
            quotaErrorsToday = stats.quotaErrors,
            lastQuotaError = lastQuotaErr
        )
    }

    companion object {
        // YouTube Data API quota resets at midnight Pacific Time.
        fun todayPtDate(): String {
            val fmt = SimpleDateFormat("yyyy-MM-dd", Locale.US)
            fmt.timeZone = TimeZone.getTimeZone("America/Los_Angeles")
            return fmt.format(Date())
        }

        fun todayLocalDate(): String {
            val fmt = SimpleDateFormat("yyyy-MM-dd", Locale.US)
            return fmt.format(Date())
        }
    }
}
