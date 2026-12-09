package com.naviwealth.app

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import com.paddle.ocr.EngineConfig
import com.paddle.ocr.PaddleOCR
import com.paddle.ocr.PaddleOCRConfig
import com.paddle.ocr.util.OpenCVUtils
import java.io.File
import kotlinx.coroutines.runBlocking

/** On-demand OCR of the owner-selected share copy only. No screen or network access. */
internal object LocalReceiptOcr {
    private const val MAX_PIXELS = 4_194_304L
    private const val MAX_EDGE = 4096

    fun recognize(context: Context, file: File): String? {
        val bitmap = try { decode(file) } catch (_: Exception) { null } ?: return null
        return try {
            if (!OpenCVUtils.init(context.applicationContext)) return null
            runBlocking {
                val ocr = PaddleOCR.create(
                    context.applicationContext,
                    PaddleOCRConfig(detLimitSideLen = 736, detMaxCandidates = 160),
                    EngineConfig(numThreads = 2),
                )
                try {
                    val result = ocr.recognize(bitmap)
                    ReceiptTextCandidate.fromLines(result.results.map { it.text to it.confidence })
                } finally {
                    ocr.release()
                }
            }
        } catch (_: Exception) {
            null
        } catch (_: LinkageError) {
            null
        } finally {
            bitmap.recycle()
        }
    }

    private fun decode(file: File): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.absolutePath, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        var sample = 1
        while (bounds.outWidth.toLong() / sample * (bounds.outHeight.toLong() / sample) > MAX_PIXELS ||
            maxOf(bounds.outWidth, bounds.outHeight) / sample > MAX_EDGE) {
            sample *= 2
        }
        val decoded = BitmapFactory.decodeFile(file.absolutePath, BitmapFactory.Options().apply {
            inSampleSize = sample
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }) ?: return null
        if (decoded.width.toLong() * decoded.height > MAX_PIXELS || maxOf(decoded.width, decoded.height) > MAX_EDGE) {
            decoded.recycle()
            return null
        }
        return decoded
    }
}
