package io.seshreel.mobile.media

import android.content.Context
import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import kotlin.math.max
import kotlin.math.roundToInt

data class VideoProbe(
    val durationSecs: Double,
    val width: Int,
    val height: Int,
    val sizeBytes: Long
) {
    fun isShort(maxDurationSecs: Int, requireVertical: Boolean): Boolean {
        if (durationSecs <= 0.0 || durationSecs > maxDurationSecs) return false
        return if (requireVertical) height >= width else true
    }
}

object VideoInspector {
    suspend fun probeFile(file: File): VideoProbe = withContext(Dispatchers.IO) {
        val retriever = MediaMetadataRetriever()
        try {
            retriever.setDataSource(file.absolutePath)
            val durMs = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)
                ?.toLongOrNull() ?: 0L
            val rawW = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH)
                ?.toIntOrNull() ?: 0
            val rawH = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT)
                ?.toIntOrNull() ?: 0
            val rot = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION)
                ?.toIntOrNull() ?: 0
            val (w, h) = if (rot == 90 || rot == 270) rawH to rawW else rawW to rawH
            VideoProbe(
                durationSecs = durMs / 1000.0,
                width = w,
                height = h,
                sizeBytes = file.length()
            )
        } finally {
            runCatching { retriever.release() }
        }
    }

    suspend fun probeUri(context: Context, uri: Uri): VideoProbe? = withContext(Dispatchers.IO) {
        val retriever = MediaMetadataRetriever()
        try {
            retriever.setDataSource(context, uri)
            val durMs = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)
                ?.toLongOrNull() ?: 0L
            val rawW = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH)
                ?.toIntOrNull() ?: 0
            val rawH = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT)
                ?.toIntOrNull() ?: 0
            val rot = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION)
                ?.toIntOrNull() ?: 0
            val (w, h) = if (rot == 90 || rot == 270) rawH to rawW else rawW to rawH
            VideoProbe(durationSecs = durMs / 1000.0, width = w, height = h, sizeBytes = 0L)
        } catch (_: Exception) {
            null
        } finally {
            runCatching { retriever.release() }
        }
    }

    suspend fun extractFrames(
        file: File,
        outDir: File,
        durationSecs: Double,
        frameCount: Int
    ): List<File> = withContext(Dispatchers.IO) {
        outDir.mkdirs()
        val count = frameCount.coerceIn(1, 16)
        val durUs = (max(durationSecs, 0.5) * 1_000_000.0).toLong()
        val retriever = MediaMetadataRetriever()
        val results = mutableListOf<File>()
        try {
            retriever.setDataSource(file.absolutePath)
            for (i in 0 until count) {
                val frac = (i + 0.5) / count.toDouble()
                val timeUs = (durUs * frac).toLong().coerceIn(0L, max(0L, durUs - 50_000L))
                val bmp = retriever.getFrameAtTime(timeUs, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
                    ?: retriever.getFrameAtTime(timeUs, MediaMetadataRetriever.OPTION_CLOSEST)
                    ?: continue
                val scaled = scaleDown(bmp, 960)
                val outFile = File(outDir, "frame_${String.format("%02d", i)}.jpg")
                FileOutputStream(outFile).use { fos ->
                    scaled.compress(Bitmap.CompressFormat.JPEG, 82, fos)
                }
                if (scaled !== bmp) scaled.recycle()
                bmp.recycle()
                results.add(outFile)
            }
        } finally {
            runCatching { retriever.release() }
        }
        results
    }

    private fun scaleDown(bitmap: Bitmap, maxWidth: Int): Bitmap {
        if (bitmap.width <= maxWidth) return bitmap
        val ratio = maxWidth.toFloat() / bitmap.width.toFloat()
        val targetH = (bitmap.height * ratio).roundToInt().coerceAtLeast(1)
        return Bitmap.createScaledBitmap(bitmap, maxWidth, targetH, true)
    }
}
