package io.seshreel.mobile.data.repo

import android.content.ContentValues
import io.seshreel.mobile.data.LocalDb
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
    private val dailyLimitProvider: () -> Int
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
        return QuotaSummary(date = date, usedUnits = used, dailyLimit = dailyLimit, entries = entries)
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
