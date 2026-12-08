package com.qoro.voice.overlay

import android.annotation.SuppressLint
import android.app.Service
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.IBinder
import android.provider.Settings
import android.util.Log
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.WindowManager
import android.widget.TextView
import com.qoro.voice.ui.QoroSessionHolder
import uniffi.qoro_core.TalkMode
import kotlin.math.abs

/**
 * Calm translucent warm-dusk draggable gaming overlay pill wired to PTT / Mute.
 */
class FloatingPttService : Service() {
    private var windowManager: WindowManager? = null
    private var pillView: TextView? = null
    private var layoutParams: WindowManager.LayoutParams? = null

    override fun onCreate() {
        super.onCreate()
        if (!Settings.canDrawOverlays(this)) {
            stopSelf()
            return
        }
        windowManager = getSystemService(Context.WINDOW_SERVICE) as? WindowManager
        if (windowManager == null) {
            stopSelf()
            return
        }
        attachOverlayPill()
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun attachOverlayPill() {
        val wm = windowManager ?: return
        val density = resources.displayMetrics.density
        val padH = (16 * density).toInt()
        val padV = (10 * density).toInt()
        val screenWidth = resources.displayMetrics.widthPixels

        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = (16 * density).toInt()
            y = (240 * density).toInt()
        }

        val pill = TextView(this).apply {
            textSize = 13f
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setPadding(padH, padV, padH, padV)
            alpha = 0.88f
        }
        applyPillStyle(pill, pressed = false, density = density)

        var initialX = 0
        var initialY = 0
        var initialTouchX = 0f
        var initialTouchY = 0f
        var dragging = false

        pill.setOnTouchListener { v, event ->
            val state = QoroSessionHolder.uiState.value
            val isPtt = state.settings.talkMode == TalkMode.PUSH_TO_TALK

            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    initialX = params.x
                    initialY = params.y
                    initialTouchX = event.rawX
                    initialTouchY = event.rawY
                    dragging = false
                    pill.alpha = 1.0f
                    if (isPtt) {
                        v.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                        QoroSessionHolder.setPttActive(true)
                        applyPillStyle(pill, pressed = true, density = density)
                    }
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = (event.rawX - initialTouchX).toInt()
                    val dy = (event.rawY - initialTouchY).toInt()
                    if (abs(dx) > 12 || abs(dy) > 12) {
                        dragging = true
                        params.x = initialX + dx
                        params.y = initialY + dy
                        runCatching { wm.updateViewLayout(pill, params) }
                    }
                    true
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    pill.alpha = 0.88f
                    if (dragging) {
                        val mid = screenWidth / 2
                        val margin = (14 * density).toInt()
                        params.x = if (params.x + pill.width / 2 < mid) {
                            margin
                        } else {
                            (screenWidth - pill.width - margin).coerceAtLeast(margin)
                        }
                        runCatching { wm.updateViewLayout(pill, params) }
                    }
                    if (isPtt) {
                        QoroSessionHolder.setPttActive(false)
                        applyPillStyle(pill, pressed = false, density = density)
                    } else if (!dragging && event.actionMasked == MotionEvent.ACTION_UP) {
                        v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                        QoroSessionHolder.toggleSelfMute()
                        applyPillStyle(pill, pressed = false, density = density)
                    }
                    true
                }
                else -> false
            }
        }

        val added = runCatching {
            wm.addView(pill, params)
            layoutParams = params
            pillView = pill
        }.onFailure { err ->
            Log.e(TAG, "Failed to attach floating PTT overlay", err)
            stopSelf()
        }.isSuccess
        if (!added) {
            pillView = null
        }
    }

    private fun applyPillStyle(pill: TextView, pressed: Boolean, density: Float) {
        val state = QoroSessionHolder.uiState.value
        val isPtt = state.settings.talkMode == TalkMode.PUSH_TO_TALK

        // Warm dusk Catppuccin Mocha pastel styling (no harsh neon strokes)
        val (label, strokeHex, textHex) = when {
            isPtt && pressed -> Triple("qoro · konuş", "#A6E3A1", "#A6E3A1")
            isPtt -> Triple("qoro · bas-konuş", "#B4BEFE", "#CDD6F4")
            state.selfMuted -> Triple("qoro · sessiz", "#F38BA8", "#F38BA8")
            else -> Triple("qoro · açık", "#A6E3A1", "#CDD6F4")
        }

        pill.text = label
        pill.setTextColor(Color.parseColor(textHex))
        pill.background = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = 999f * density
            setColor(Color.parseColor("#DB181825"))
            setStroke((1.2f * density).toInt().coerceAtLeast(1), Color.parseColor(strokeHex))
        }
    }

    override fun onDestroy() {
        val wm = windowManager
        pillView?.let { view ->
            runCatching { wm?.removeView(view) }
        }
        pillView = null
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    companion object {
        private const val TAG = "QoroFloatingPtt"

        fun start(context: Context) {
            runCatching {
                if (Settings.canDrawOverlays(context)) {
                    context.startService(Intent(context, FloatingPttService::class.java))
                }
            }.onFailure { err ->
                Log.w(TAG, "Unable to start FloatingPttService", err)
            }
        }

        fun stop(context: Context) {
            runCatching {
                context.stopService(Intent(context, FloatingPttService::class.java))
            }
        }
    }
}
