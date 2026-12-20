package io.seshreel.mobile.media

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.transformer.Composition
import androidx.media3.transformer.EditedMediaItem
import androidx.media3.transformer.EditedMediaItemSequence
import androidx.media3.transformer.ExportException
import androidx.media3.transformer.ExportResult
import androidx.media3.transformer.Transformer
import io.seshreel.mobile.domain.AiEditPlan
import io.seshreel.mobile.domain.EditingPreset
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileInputStream
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

data class EditOutcome(
    val outputFile: File,
    val edited: Boolean,
    val note: String
)

object VideoEditor {
    /**
     * Hardware-accelerated on-device editing via AndroidX Media3 Transformer.
     * Falls back cleanly to the original video if the device codec rejects export.
     */
    suspend fun editVideo(
        context: Context,
        sourceFile: File,
        outputFile: File,
        durationSecs: Double,
        preset: EditingPreset,
        trimEdgeSecs: Float,
        aiPlan: AiEditPlan?
    ): EditOutcome {
        if (preset == EditingPreset.None) {
            return EditOutcome(sourceFile, edited = false, note = "Sem edição")
        }

        val durMs = (durationSecs * 1000.0).toLong().coerceAtLeast(0L)
        val segments: List<Pair<Long, Long>> = when {
            preset == EditingPreset.AiDirected && aiPlan != null && aiPlan.keepSegments.isNotEmpty() -> {
                val sorted = aiPlan.keepSegments.mapNotNull { seg ->
                    val s = (seg.startSecs * 1000.0).toLong().coerceIn(0L, durMs)
                    val e = (seg.endSecs * 1000.0).toLong().coerceIn(0L, durMs)
                    if (e - s >= 500L) s to e else null
                }.sortedBy { it.first }
                // Merge overlapping/adjacent segments so Media3 never repeats footage.
                val merged = mutableListOf<Pair<Long, Long>>()
                for (seg in sorted) {
                    val last = merged.lastOrNull()
                    if (last != null && seg.first <= last.second) {
                        merged[merged.lastIndex] = last.first to maxOf(last.second, seg.second)
                    } else {
                        merged.add(seg)
                    }
                }
                merged
            }
            durMs > 8_000L && trimEdgeSecs > 0f -> {
                val trimMs = (trimEdgeSecs * 1000f).toLong().coerceIn(0L, 1_500L)
                if (durMs - (trimMs * 2) >= 2_000L) listOf(trimMs to (durMs - trimMs))
                else emptyList()
            }
            else -> emptyList()
        }

        if (segments.isEmpty() || (segments.size == 1 && segments[0].first == 0L && segments[0].second >= durMs)) {
            return EditOutcome(sourceFile, edited = false, note = "Nenhum corte aplicável")
        }

        outputFile.parentFile?.mkdirs()
        if (outputFile.exists()) outputFile.delete()

        val sourceUri = Uri.fromFile(sourceFile)
        val items = segments.map { (startMs, endMs) ->
            val mediaItem = MediaItem.Builder()
                .setUri(sourceUri)
                .setClippingConfiguration(
                    MediaItem.ClippingConfiguration.Builder()
                        .setStartPositionMs(startMs)
                        .setEndPositionMs(endMs)
                        .build()
                )
                .build()
            EditedMediaItem.Builder(mediaItem).build()
        }

        return try {
            runTransformer(context, items, outputFile)
            if (outputFile.exists() && outputFile.length() > 1024L) {
                EditOutcome(
                    outputFile = outputFile,
                    edited = true,
                    note = "${segments.size} trecho(s) processado(s)"
                )
            } else {
                EditOutcome(sourceFile, edited = false, note = "Saída vazia; mantendo original")
            }
        } catch (ce: kotlinx.coroutines.CancellationException) {
            outputFile.delete()
            throw ce
        } catch (e: Exception) {
            outputFile.delete()
            EditOutcome(
                sourceFile,
                edited = false,
                note = "Edição ignorada (${e.message ?: "codec"}); mantendo original"
            )
        }
    }

    private suspend fun runTransformer(
        context: Context,
        items: List<EditedMediaItem>,
        outputFile: File
    ) = withContext(Dispatchers.Main) {
        suspendCancellableCoroutine<Unit> { cont ->
            val transformer = Transformer.Builder(context)
                .setVideoMimeType(MimeTypes.VIDEO_H264)
                .setAudioMimeType(MimeTypes.AUDIO_AAC)
                .addListener(object : Transformer.Listener {
                    override fun onCompleted(composition: Composition, exportResult: ExportResult) {
                        if (cont.isActive) cont.resume(Unit)
                    }

                    override fun onError(
                        composition: Composition,
                        exportResult: ExportResult,
                        exportException: ExportException
                    ) {
                        if (cont.isActive) cont.resumeWithException(exportException)
                    }
                })
                .build()

            val sequence = EditedMediaItemSequence.Builder(items).build()
            val composition = Composition.Builder(sequence)
                .setHdrMode(Composition.HDR_MODE_TONE_MAP_HDR_TO_SDR_USING_OPEN_GL)
                .build()
            transformer.start(composition, outputFile.absolutePath)

            cont.invokeOnCancellation {
                android.os.Handler(android.os.Looper.getMainLooper()).post {
                    runCatching { transformer.cancel() }
                }
            }
        }
    }

    /**
     * Saves the final MP4 into the user's Movies/SeshReel folder via MediaStore (scoped storage safe).
     */
    suspend fun saveVideoToGallery(
        context: Context,
        sourceFile: File,
        displayName: String
    ): String? = withContext(Dispatchers.IO) {
        val safeName = displayName
            .replace(Regex("[^a-zA-Z0-9._ -]"), "_")
            .trim()
            .ifEmpty { "seshreel_${System.currentTimeMillis()}" }
        val fileName = if (safeName.endsWith(".mp4", ignoreCase = true)) safeName else "$safeName.mp4"

        val values = ContentValues().apply {
            put(MediaStore.Video.Media.DISPLAY_NAME, fileName)
            put(MediaStore.Video.Media.MIME_TYPE, "video/mp4")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                put(MediaStore.Video.Media.RELATIVE_PATH, "${Environment.DIRECTORY_MOVIES}/SeshReel")
                put(MediaStore.Video.Media.IS_PENDING, 1)
            }
        }

        val resolver = context.contentResolver
        val uri = resolver.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, values) ?: return@withContext null
        try {
            val out = resolver.openOutputStream(uri)
                ?: throw IllegalStateException("Não foi possível abrir saída no MediaStore.")
            out.use { stream ->
                FileInputStream(sourceFile).use { input ->
                    input.copyTo(stream)
                }
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val done = ContentValues().apply { put(MediaStore.Video.Media.IS_PENDING, 0) }
                resolver.update(uri, done, null, null)
            }
            uri.toString()
        } catch (_: Exception) {
            runCatching { resolver.delete(uri, null, null) }
            null
        }
    }
}
