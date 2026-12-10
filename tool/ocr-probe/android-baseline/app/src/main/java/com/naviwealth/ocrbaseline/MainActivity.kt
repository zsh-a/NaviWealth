package com.naviwealth.ocrbaseline

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Bundle
import android.widget.TextView
import com.paddle.ocr.EngineConfig
import com.paddle.ocr.PaddleOCR
import com.paddle.ocr.PaddleOCRConfig
import com.paddle.ocr.util.OpenCVUtils
import java.io.File
import java.io.Writer
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject

/** Standalone benchmark of the existing SDK with synthetic fixtures packaged as assets. */
class MainActivity : Activity() {
    private val maxPixels = 4_194_304L
    private val maxEdge = 4096

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val status = TextView(this).apply { text = "Running local OCR baseline…" }
        setContentView(status)
        val done = File(filesDir, "done.txt")
        done.delete()
        Thread {
            val completed = runCatching {
                File(filesDir, "results.jsonl").bufferedWriter().use { output ->
                    val ok = runBlocking { benchmark(output) }
                    peakRss()?.let { emit(output, JSONObject().put("kind", "rss").put("peak_rss_kib", it)) }
                    ok
                }
            }
            val success = completed.getOrDefault(false)
            done.writeText(if (success) "ok\n" else "error\n")
            runOnUiThread { status.text = if (success) "Baseline complete" else "Baseline failed" }
            completed.exceptionOrNull()?.let { android.util.Log.e("OcrBaseline", "Benchmark failed", it) }
        }.start()
    }

    private suspend fun benchmark(output: Writer): Boolean {
        val fixtures = assets.list("")!!.filter {
            it.endsWith(".png", true) || it.endsWith(".jpg", true) || it.endsWith(".jpeg", true)
        }.sorted()
        check(fixtures.isNotEmpty()) { "No fixture images packaged" }
        val started = System.nanoTime()
        val engine = try {
            check(OpenCVUtils.init(applicationContext)) { "OpenCV failed to load" }
            PaddleOCR.create(
                applicationContext,
                PaddleOCRConfig(detLimitSideLen = 736, detMaxCandidates = 160),
                EngineConfig(numThreads = 2),
            )
        } catch (error: Throwable) {
            emit(output, JSONObject().put("kind", "init").put("ms", elapsed(started)).put("error", error.toString()))
            return false
        }
        emit(output, JSONObject().put("kind", "init").put("ms", elapsed(started)))
        var ok = true
        try {
            repeat(2) { run ->
                for (fixture in fixtures) {
                    val begin = System.nanoTime()
                    val event = JSONObject().put("kind", "ocr").put("file", fixture).put("run", run)
                    val lines = JSONArray()
                    try {
                        val bitmap = checkNotNull(decode(fixture)) { "BitmapFactory decode failed" }
                        try {
                            // The SDK has already applied the native BoxSorter order.
                            val result = engine.recognize(bitmap)
                            for (line in result.results) {
                                lines.put(JSONObject().put("text", line.text).put("confidence", line.confidence.toDouble()))
                            }
                        } finally {
                            bitmap.recycle()
                        }
                    } catch (error: Throwable) {
                        ok = false
                        event.put("error", error.toString())
                    }
                    event.put("ms", elapsed(begin)).put("lines", lines)
                    emit(output, event)
                }
            }
        } finally {
            engine.release()
        }
        return ok
    }

    // Same bounds, ARGB_8888 format and downsampling policy as LocalReceiptOcr.
    private fun decode(name: String): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        assets.open(name).use { BitmapFactory.decodeStream(it, null, bounds) }
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        var sample = 1
        while (bounds.outWidth.toLong() / sample * (bounds.outHeight.toLong() / sample) > maxPixels ||
            maxOf(bounds.outWidth, bounds.outHeight) / sample > maxEdge) {
            sample *= 2
        }
        val decoded = assets.open(name).use {
            BitmapFactory.decodeStream(it, null, BitmapFactory.Options().apply {
                inSampleSize = sample
                inPreferredConfig = Bitmap.Config.ARGB_8888
            })
        } ?: return null
        if (decoded.width.toLong() * decoded.height > maxPixels || maxOf(decoded.width, decoded.height) > maxEdge) {
            decoded.recycle()
            return null
        }
        return decoded
    }

    private fun elapsed(started: Long): Double = (System.nanoTime() - started) / 1_000_000.0

    private fun emit(output: Writer, event: JSONObject) {
        output.write(event.toString())
        output.write("\n")
        output.flush()
    }

    private fun peakRss(): Long? = runCatching {
        File("/proc/self/status").useLines { lines ->
            lines.firstOrNull { it.startsWith("VmHWM:") }?.trim()?.split(Regex("\\s+"))?.getOrNull(1)?.toLongOrNull()
        }
    }.getOrNull()
}
