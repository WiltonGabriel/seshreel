package io.seshreel.mobile.media

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import io.seshreel.mobile.domain.ThumbnailStyle
import java.io.File
import java.io.FileOutputStream
import kotlin.math.max

/**
 * Pure native Android Canvas thumbnail renderer (1280x720 16:9, JPEG <= 2 MB for YouTube).
 */
object ThumbnailRenderer {
    private const val WIDTH = 1280
    private const val HEIGHT = 720

    fun render(
        sourceFrame: File,
        outFile: File,
        style: ThumbnailStyle,
        headline: String,
        sublabel: String,
        accentHex: String,
        episodeNumber: Int
    ): Boolean {
        val raw = BitmapFactory.decodeFile(sourceFrame.absolutePath) ?: return false
        val target = Bitmap.createBitmap(WIDTH, HEIGHT, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(target)

        // Center-crop source frame to 1280x720 with subtle contrast/saturation boost.
        val scale = max(WIDTH.toFloat() / raw.width, HEIGHT.toFloat() / raw.height)
        val drawW = raw.width * scale
        val drawH = raw.height * scale
        val left = (WIDTH - drawW) / 2f
        val top = (HEIGHT - drawH) / 2f

        val enhancePaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        val cm = ColorMatrix().apply {
            setSaturation(1.08f)
        }
        enhancePaint.colorFilter = ColorMatrixColorFilter(cm)
        canvas.drawBitmap(raw, null, RectF(left, top, left + drawW, top + drawH), enhancePaint)
        raw.recycle()

        val accentColor = parseHexColor(accentHex, Color.parseColor("#1E3A8A"))

        when (style) {
            ThumbnailStyle.Clean -> Unit
            ThumbnailStyle.Episode -> drawEpisodeBadge(canvas, episodeNumber, accentColor)
            ThumbnailStyle.Editorial, ThumbnailStyle.AiGenerated -> {
                drawEditorialOverlay(canvas, headline, sublabel, accentColor)
            }
        }

        outFile.parentFile?.mkdirs()
        FileOutputStream(outFile).use { fos ->
            target.compress(Bitmap.CompressFormat.JPEG, 90, fos)
        }
        target.recycle()
        return outFile.exists()
    }

    private fun drawEpisodeBadge(canvas: Canvas, episodeNumber: Int, accentColor: Int) {
        val label = "#${String.format("%02d", episodeNumber)}"
        val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.WHITE
            textSize = 54f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            textAlign = Paint.Align.CENTER
        }
        val padX = 34f
        val textW = textPaint.measureText(label)
        val boxW = textW + padX * 2f
        val boxH = 88f
        val right = WIDTH - 44f
        val bottom = HEIGHT - 40f
        val rect = RectF(right - boxW, bottom - boxH, right, bottom)
        val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.argb(225, Color.red(accentColor), Color.green(accentColor), Color.blue(accentColor))
        }
        canvas.drawRoundRect(rect, 22f, 22f, bgPaint)
        val fm = textPaint.fontMetrics
        val textY = rect.centerY() - (fm.ascent + fm.descent) / 2f
        canvas.drawText(label, rect.centerX(), textY, textPaint)
    }

    @Suppress("DEPRECATION")
    private fun drawEditorialOverlay(
        canvas: Canvas,
        headlineRaw: String,
        sublabelRaw: String,
        accentColor: Int
    ) {
        // Subtle institutional gradient scrim at bottom half.
        val scrimPaint = Paint().apply {
            shader = LinearGradient(
                0f, HEIGHT * 0.35f,
                0f, HEIGHT.toFloat(),
                intArrayOf(
                    Color.argb(0, 10, 14, 24),
                    Color.argb(175, 10, 14, 24),
                    Color.argb(240, 10, 14, 24)
                ),
                floatArrayOf(0f, 0.55f, 1f),
                Shader.TileMode.CLAMP
            )
        }
        canvas.drawRect(0f, HEIGHT * 0.35f, WIDTH.toFloat(), HEIGHT.toFloat(), scrimPaint)

        // Crisp vertical accent bar on the left.
        val barPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = accentColor }
        val barLeft = 56f
        val barTop = HEIGHT - 235f
        val barBottom = HEIGHT - 56f
        canvas.drawRoundRect(RectF(barLeft, barTop, barLeft + 14f, barBottom), 7f, 7f, barPaint)

        // Optional sober sublabel pill above headline.
        val sublabel = sublabelRaw.trim().uppercase()
        if (sublabel.isNotEmpty()) {
            val pillTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = Color.WHITE
                textSize = 24f
                letterSpacing = 0.08f
                typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            }
            val tw = pillTextPaint.measureText(sublabel)
            val pillRect = RectF(barLeft + 38f, barTop, barLeft + 38f + tw + 36f, barTop + 44f)
            canvas.drawRoundRect(pillRect, 10f, 10f, barPaint)
            val fm = pillTextPaint.fontMetrics
            canvas.drawText(
                sublabel,
                pillRect.left + 18f,
                pillRect.centerY() - (fm.ascent + fm.descent) / 2f,
                pillTextPaint
            )
        }

        // Bold crisp uppercase headline (auto-wrapped up to 2 lines).
        val cleanHeadline = headlineRaw.trim().ifEmpty { "ATUALIZAÇÃO" }.uppercase().take(48)
        val textPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.WHITE
            textSize = 64f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            setShadowLayer(8f, 0f, 3f, Color.argb(140, 0, 0, 0))
        }
        val textWidth = (WIDTH - (barLeft + 38f) - 56f).toInt()
        val layout = StaticLayout.Builder
            .obtain(cleanHeadline, 0, cleanHeadline.length, textPaint, textWidth)
            .setAlignment(Layout.Alignment.ALIGN_NORMAL)
            .setMaxLines(2)
            .setLineSpacing(6f, 1.0f)
            .build()

        canvas.save()
        canvas.translate(barLeft + 38f, barTop + if (sublabel.isNotEmpty()) 58f else 18f)
        layout.draw(canvas)
        canvas.restore()
    }

    private fun parseHexColor(hex: String, fallback: Int): Int =
        runCatching { Color.parseColor(hex.trim()) }.getOrDefault(fallback)
}
