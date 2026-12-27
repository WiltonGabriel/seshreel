package io.seshreel.mobile.ai

import io.seshreel.mobile.domain.AiChapter
import io.seshreel.mobile.domain.AiEditPlan
import io.seshreel.mobile.domain.AiEditSegment
import io.seshreel.mobile.domain.AiMetadata
import org.json.JSONObject

object JsonParser {
    fun extractJsonObject(raw: String): JSONObject? {
        val trimmed = raw.trim()
        val stripped = trimmed
            .removePrefix("```json")
            .removePrefix("```")
            .removeSuffix("```")
            .trim()
        val start = stripped.indexOf('{')
        val end = stripped.lastIndexOf('}')
        if (start < 0 || end <= start) return null
        return runCatching { JSONObject(stripped.substring(start, end + 1)) }.getOrNull()
    }

    fun parseMetadata(raw: String, fallbackTitle: String): AiMetadata? {
        val obj = extractJsonObject(raw) ?: return null
        val title = obj.optString("title").trim().ifEmpty { fallbackTitle }
        val desc = obj.optString("description").trim()
        val headline = obj.optString("thumbnail_headline").trim()
        val frameIdx = obj.optInt("thumbnail_frame_index", 0).coerceAtLeast(0)

        val chapters = mutableListOf<AiChapter>()
        val chArr = obj.optJSONArray("chapters")
        if (chArr != null) {
            for (i in 0 until chArr.length()) {
                val ch = chArr.optJSONObject(i) ?: continue
                val ts = ch.optString("timestamp").trim()
                val ct = ch.optString("title").trim()
                if (ts.isNotEmpty() && ct.isNotEmpty()) chapters.add(AiChapter(ts, ct))
            }
        }

        val tags = mutableListOf<String>()
        val tagsArr = obj.optJSONArray("tags")
        if (tagsArr != null) {
            for (i in 0 until tagsArr.length()) {
                val t = tagsArr.optString(i).trim()
                if (t.isNotEmpty()) tags.add(t)
            }
        }

        return AiMetadata(
            title = title.take(95),
            description = desc,
            chapters = chapters,
            tags = tags.take(15),
            thumbnailFrameIndex = frameIdx,
            thumbnailHeadline = headline.take(40)
        )
    }

    fun parseEditPlan(raw: String): AiEditPlan? {
        val obj = extractJsonObject(raw) ?: return null
        val arr = obj.optJSONArray("keep_segments") ?: return null
        val segments = mutableListOf<AiEditSegment>()
        for (i in 0 until arr.length()) {
            val s = arr.optJSONObject(i) ?: continue
            val start = s.optDouble("start_secs", -1.0)
            val end = s.optDouble("end_secs", -1.0)
            if (start >= 0.0 && end > start) {
                segments.add(
                    AiEditSegment(
                        startSecs = start,
                        endSecs = end,
                        reason = s.optString("reason", "")
                    )
                )
            }
        }
        return AiEditPlan(
            keepSegments = segments,
            notes = obj.optString("notes", ""),
            skipRecommended = obj.optBoolean("skip_recommended", false),
            skipReason = obj.optString("skip_reason", "").trim().takeIf { it.isNotEmpty() }
        )
    }
}
