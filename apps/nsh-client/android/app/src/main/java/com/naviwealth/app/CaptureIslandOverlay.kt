package com.naviwealth.app

import android.accessibilityservice.AccessibilityService
import android.app.ActivityOptions
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager
import android.view.animation.AccelerateInterpolator
import android.view.animation.OvershootInterpolator
import android.widget.LinearLayout
import android.widget.TextView

/**
 * Clean, spacious floating banner anchored cleanly below the status bar via
 * `TYPE_ACCESSIBILITY_OVERLAY` when a payment receipt is automatically captured.
 *
 * Requires no extra overlay permission (`SYSTEM_ALERT_WINDOW`), avoids cutout
 * occlusion and status-bar touch interception, auto-dismisses after ~4.5s, and
 * launches NaviWealth's pending receipt review on tap.
 */
internal class CaptureIslandOverlay(private val service: AccessibilityService) {
    companion object {
        private const val AUTO_DISMISS_MS = 4500L
        private const val ENTER_MS = 260L
        private const val EXIT_MS = 200L
    }

    private val main = Handler(Looper.getMainLooper())
    private val windowManager: WindowManager? =
        service.getSystemService(Context.WINDOW_SERVICE) as? WindowManager
    private var currentView: View? = null
    private var dismissTask: Runnable? = null

    fun show(receipt: PaymentScreenExtractor.ExtractedReceipt, result: (String?) -> Unit) {
        main.post {
            result(showOnMain(receipt))
        }
    }

    fun dismissNow() {
        main.post {
            removeCurrentView()
        }
    }

    private fun showOnMain(receipt: PaymentScreenExtractor.ExtractedReceipt): String? {
        val wm = windowManager ?: return "manager_unavailable"
        // The visible banner is a spool reminder, not a second transaction decision.
        if (currentView != null) return null

        val banner = buildBannerView(receipt)
        val bannerWidth = (service.resources.displayMetrics.widthPixels - dp(32f))
            .coerceIn(dp(280f), dp(380f))
        val params = WindowManager.LayoutParams(
            bannerWidth,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL
            y = statusBarOffsetPx()
        }

        try {
            wm.addView(banner, params)
            currentView = banner
        } catch (_: Exception) {
            return "overlay_failed"
        }

        banner.alpha = 0f
        banner.scaleX = 0.94f
        banner.scaleY = 0.94f
        banner.translationY = -dp(26f).toFloat()
        banner.animate()
            .alpha(1f)
            .scaleX(1f)
            .scaleY(1f)
            .translationY(0f)
            .setDuration(ENTER_MS)
            .setInterpolator(OvershootInterpolator(0.75f))
            .start()

        val task = Runnable { animateOutAndRemove(banner) }
        dismissTask = task
        main.postDelayed(task, AUTO_DISMISS_MS)
        return null
    }

    private fun buildBannerView(receipt: PaymentScreenExtractor.ExtractedReceipt): View {
        val context: Context = service
        val onTap = View.OnClickListener {
            openReceiptReview()
            main.postDelayed({ removeCurrentView() }, 150L)
        }

        val root = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            isClickable = true
            isFocusable = false
            setPadding(dp(18f), dp(14f), dp(14f), dp(14f))
            elevation = dp(14f).toFloat()
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(22f).toFloat()
                setColor(Color.parseColor("#F2161922"))
                setStroke(dp(1f), Color.parseColor("#3D7B84F8"))
            }
            setOnClickListener(onTap)
        }

        // Calm status indicator dot
        val dot = View(context).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(Color.parseColor("#34D399"))
            }
            layoutParams = LinearLayout.LayoutParams(dp(9f), dp(9f)).apply {
                marginEnd = dp(12f)
            }
        }
        root.addView(dot)

        // Two-line summary with clear visual hierarchy
        val textCol = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0,
                LinearLayout.LayoutParams.WRAP_CONTENT,
                1f,
            ).apply {
                marginEnd = dp(12f)
            }
        }

        val title = TextView(context).apply {
            text = context.getString(R.string.capture_island_title, receipt.amountText)
            setTextColor(Color.parseColor("#F8FAFF"))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f)
            typeface = Typeface.DEFAULT_BOLD
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }
        val subtitleText = if (!receipt.payee.isNullOrEmpty()) {
            context.getString(R.string.capture_island_subtitle, receipt.payee, receipt.heading)
        } else {
            receipt.heading
        }
        val subtitle = TextView(context).apply {
            text = subtitleText
            setTextColor(Color.parseColor("#A7B0C2"))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply {
                topMargin = dp(2f)
            }
        }
        textCol.addView(title)
        textCol.addView(subtitle)
        root.addView(textCol)

        // Clean Iris action pill
        val action = TextView(context).apply {
            text = context.getString(R.string.capture_island_action)
            setTextColor(Color.parseColor("#E4E8FF"))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            typeface = Typeface.DEFAULT_BOLD
            isClickable = true
            setPadding(dp(14f), dp(7f), dp(14f), dp(7f))
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(18f).toFloat()
                setColor(Color.parseColor("#52545DD8"))
            }
            setOnClickListener(onTap)
        }
        root.addView(action)

        return root
    }

    private fun openReceiptReview() {
        val intent = Intent(service, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
            putExtra(PaymentAccessibilityService.EXTRA_OPEN_RECEIPTS, true)
        }
        try {
            val pendingIntent = PendingIntent.getActivity(
                service,
                0,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            if (Build.VERSION.SDK_INT >= 34) {
                val options = ActivityOptions.makeBasic()
                    .setPendingIntentBackgroundActivityStartMode(
                        ActivityOptions.MODE_BACKGROUND_ACTIVITY_START_ALLOWED,
                    )
                pendingIntent.send(service, 0, null, null, null, null, options.toBundle())
            } else {
                pendingIntent.send()
            }
        } catch (_: Exception) {
            try {
                service.startActivity(intent)
            } catch (_: Exception) {
                // Notification remains available if background launch is blocked by ROM.
            }
        }
    }

    private fun animateOutAndRemove(target: View) {
        if (currentView !== target) return
        target.animate()
            .alpha(0f)
            .scaleX(0.95f)
            .scaleY(0.95f)
            .translationY(-dp(20f).toFloat())
            .setDuration(EXIT_MS)
            .setInterpolator(AccelerateInterpolator())
            .withEndAction {
                if (currentView === target) {
                    removeCurrentView()
                }
            }
            .start()
    }

    private fun removeCurrentView() {
        dismissTask?.let { main.removeCallbacks(it) }
        dismissTask = null
        val view = currentView ?: return
        currentView = null
        view.animate().cancel()
        try {
            windowManager?.removeViewImmediate(view)
        } catch (_: Exception) {
            // Already detached.
        }
    }

    private fun statusBarOffsetPx(): Int {
        val barHeight = if (Build.VERSION.SDK_INT >= 30) {
            windowManager?.currentWindowMetrics?.windowInsets
                ?.getInsets(WindowInsets.Type.statusBars())?.top
                ?.takeIf { it > 0 }
                ?: dp(34f)
        } else {
            dp(32f)
        }
        return barHeight + dp(10f)
    }

    private fun dp(value: Float): Int =
        TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value,
            service.resources.displayMetrics,
        ).toInt()
}
