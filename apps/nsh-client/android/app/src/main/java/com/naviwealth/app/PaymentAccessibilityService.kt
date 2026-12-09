package com.naviwealth.app

import android.Manifest
import android.accessibilityservice.AccessibilityService
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import java.io.File
import java.util.concurrent.Executors

/**
 * Local-only Android AccessibilityService that observes only allowlisted
 * payment apps (WeChat and Alipay) when the owner has explicitly enabled both
 * the system service and NaviWealth's in-app toggle.
 *
 * Extracted receipts are written atomically to the app-private spool
 * (`filesDir/naviwealth-auto-receipts/`) and handed off to `MainActivity` when
 * running, or drained on next launch. Raw screen text is never persisted or
 * uploaded.
 */
class PaymentAccessibilityService : AccessibilityService() {
    companion object {
        const val EXTRA_OPEN_RECEIPTS = "com.naviwealth.app.OPEN_RECEIPTS"
        private const val CHANNEL_ID = "naviwealth_auto_receipts"
        private const val CHANNEL_NAME = "自动记账采集"
        private const val DEBOUNCE_MS = 350L
        private const val RECENT_TTL_MS = 5L * 60L * 1000L
        private const val MAX_TREE_NODES = 160
        private const val MAX_TREE_DEPTH = 18

        @Volatile
        internal var isConnected: Boolean = false
            private set

        @Volatile
        internal var onReceiptSpooled: (() -> Unit)? = null

        @Volatile
        internal var onConnectionChanged: (() -> Unit)? = null
    }

    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    private val recentLock = Any()
    private val recentCaptured = LinkedHashMap<String, Long>()
    private var pendingScan: Runnable? = null
    private lateinit var spool: AccessibilityReceiptSpool

    override fun onServiceConnected() {
        super.onServiceConnected()
        spool = AccessibilityReceiptSpool(File(filesDir, AccessibilityReceiptSpool.DIR))
        isConnected = true
        ensureNotificationChannel()
        main.post { onConnectionChanged?.invoke() }
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        if (event == null) return
        val pkg = event.packageName?.toString()
        if (!PaymentScreenExtractor.isAllowlistedPackage(pkg)) return
        if (!AccessibilityPrefs.isEnabled(this)) return

        val type = event.eventType
        if (type != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED &&
            type != AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED
        ) {
            return
        }

        // Debounce rapid layout passes on the same payment screen.
        pendingScan?.let { main.removeCallbacks(it) }
        val task = Runnable { inspectActiveWindow(pkg!!) }
        pendingScan = task
        main.postDelayed(task, DEBOUNCE_MS)
    }

    override fun onInterrupt() {
        pendingScan?.let { main.removeCallbacks(it) }
        pendingScan = null
    }

    override fun onDestroy() {
        isConnected = false
        pendingScan?.let { main.removeCallbacks(it) }
        pendingScan = null
        worker.shutdown()
        main.post { onConnectionChanged?.invoke() }
        super.onDestroy()
    }

    private fun inspectActiveWindow(expectedPackage: String) {
        if (!AccessibilityPrefs.isEnabled(this)) return
        val root = try {
            rootInActiveWindow
        } catch (_: Exception) {
            null
        } ?: return

        val rootPkg = root.packageName?.toString()
        if (rootPkg != expectedPackage) return

        val texts = ArrayList<String>(48)
        collectTexts(root, texts, 0)
        if (texts.size < 3) return

        worker.execute {
            val extracted = PaymentScreenExtractor.extract(expectedPackage, texts) ?: return@execute
            val dedupKey = "${extracted.source}|${extracted.reference}"
            if (!markCapturedIfFresh(dedupKey)) return@execute

            val written = spool.write(extracted.source, extracted.reference, extracted.canonicalText)
            if (written != null) {
                if (AccessibilityPrefs.isNotifyEnabled(this)) {
                    postCaptureNotification(extracted)
                }
                main.post { onReceiptSpooled?.invoke() }
            }
        }
    }

    private fun collectTexts(node: AccessibilityNodeInfo?, out: MutableList<String>, depth: Int) {
        if (node == null || depth > MAX_TREE_DEPTH || out.size >= MAX_TREE_NODES) return
        val text = node.text?.toString()?.trim()
        if (!text.isNullOrEmpty()) {
            out.add(text)
        } else {
            val desc = node.contentDescription?.toString()?.trim()
            if (!desc.isNullOrEmpty() && desc.length <= 120) {
                out.add(desc)
            }
        }
        val count = node.childCount
        for (i in 0 until count) {
            if (out.size >= MAX_TREE_NODES) break
            val child = try {
                node.getChild(i)
            } catch (_: Exception) {
                null
            }
            if (child != null) {
                collectTexts(child, out, depth + 1)
            }
        }
    }

    private fun markCapturedIfFresh(key: String): Boolean = synchronized(recentLock) {
        val now = System.currentTimeMillis()
        val iterator = recentCaptured.entries.iterator()
        while (iterator.hasNext()) {
            if (now - iterator.next().value > RECENT_TTL_MS) {
                iterator.remove()
            }
        }
        if (recentCaptured.containsKey(key)) return false
        recentCaptured[key] = now
        true
    }

    private fun ensureNotificationChannel() {
        val manager = getSystemService(NotificationManager::class.java) ?: return
        val channel = NotificationChannel(
            CHANNEL_ID,
            CHANNEL_NAME,
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "微信支付与支付宝自动采集到新交易时的本地提醒"
            setShowBadge(false)
        }
        manager.createNotificationChannel(channel)
    }

    private fun postCaptureNotification(receipt: PaymentScreenExtractor.ExtractedReceipt) {
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            return
        }
        val manager = getSystemService(NotificationManager::class.java) ?: return
        val launchIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
            putExtra(EXTRA_OPEN_RECEIPTS, true)
        }
        val pendingIntent = PendingIntent.getActivity(
            this,
            receipt.reference.hashCode(),
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val detail = if (!receipt.payee.isNullOrEmpty()) {
            "${receipt.payee} · ${receipt.amountText}"
        } else {
            "${receipt.heading} · ${receipt.amountText}"
        }
        val iconRes = applicationInfo.icon.takeIf { it != 0 } ?: android.R.drawable.stat_notify_sync
        val notification = Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(iconRes)
            .setContentTitle("已自动采集 1 笔支付")
            .setContentText("$detail（点击审核入账）")
            .setAutoCancel(true)
            .setContentIntent(pendingIntent)
            .build()
        manager.notify(receipt.reference.hashCode(), notification)
    }
}
