package com.qoro.voice.audio

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.qoro.voice.ui.MainActivity
import com.qoro.voice.ui.QoroSessionHolder
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Foreground service keeping 48 kHz voice I/O alive while a game runs in the foreground.
 * Strictly guards Android 14/15 FOREGROUND_SERVICE_TYPE_MICROPHONE requirements.
 */
class VoiceForegroundService : Service() {
    private var wakeLock: PowerManager.WakeLock? = null
    private lateinit var audioManager: AudioManager
    private var deviceCallback: AudioDeviceCallback? = null
    private var createdElapsedMs: Long = 0L

    override fun onCreate() {
        super.onCreate()
        createdElapsedMs = SystemClock.elapsedRealtime()
        audioManager = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        createNotificationChannel(this)

        val cb = object : AudioDeviceCallback() {
            override fun onAudioDevicesAdded(addedDevices: Array<out AudioDeviceInfo>?) {
                // Ignore the initial synthetic callback fired immediately upon registration.
                if (SystemClock.elapsedRealtime() - createdElapsedMs < 600L) return
                QoroSessionHolder.onHardwareDevicesChanged(applicationContext)
            }

            override fun onAudioDevicesRemoved(removedDevices: Array<out AudioDeviceInfo>?) {
                if (SystemClock.elapsedRealtime() - createdElapsedMs < 600L) return
                QoroSessionHolder.onHardwareDevicesChanged(applicationContext)
            }
        }
        deviceCallback = cb
        runCatching { audioManager.registerAudioDeviceCallback(cb, null) }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_TOGGLE_MUTE -> {
                QoroSessionHolder.toggleSelfMute()
                updateNotificationIfRunning(this)
                if (!isRunning.get()) {
                    stopSelf()
                    return START_NOT_STICKY
                }
            }
            ACTION_LEAVE -> {
                QoroSessionHolder.leaveRoom(applicationContext)
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_UPDATE_NOTIFICATION -> {
                updateNotificationIfRunning(this)
                if (!isRunning.get()) {
                    stopSelf()
                    return START_NOT_STICKY
                }
            }
            else -> {
                if (!hasRecordAudioPermission(this)) {
                    Log.w(TAG, "Refusing microphone FGS start without RECORD_AUDIO permission")
                    stopSelf()
                    return START_NOT_STICKY
                }
                val notification = buildNotification(this)
                val started = runCatching {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                        startForeground(
                            NOTIFICATION_ID,
                            notification,
                            ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE,
                        )
                    } else {
                        startForeground(NOTIFICATION_ID, notification)
                    }
                }.isSuccess

                if (!started) {
                    Log.e(TAG, "startForeground(microphone) failed; stopping cleanly")
                    stopSelf()
                    return START_NOT_STICKY
                }
                isRunning.set(true)
                acquireWakeLock()
            }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        isRunning.set(false)
        deviceCallback?.let { runCatching { audioManager.unregisterAudioDeviceCallback(it) } }
        deviceCallback = null
        releaseWakeLock()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun acquireWakeLock() {
        if (wakeLock?.isHeld == true) return
        runCatching {
            val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
            wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "qoro:voice_room").apply {
                setReferenceCounted(false)
                acquire(6 * 60 * 60 * 1000L) // 6h safety ceiling
            }
        }
    }

    private fun releaseWakeLock() {
        runCatching {
            if (wakeLock?.isHeld == true) {
                wakeLock?.release()
            }
        }
        wakeLock = null
    }

    companion object {
        private const val TAG = "QoroVoiceFGS"
        const val CHANNEL_ID = "qoro_voice_channel"
        const val NOTIFICATION_ID = 44301
        const val ACTION_START = "com.qoro.voice.ACTION_START"
        const val ACTION_TOGGLE_MUTE = "com.qoro.voice.ACTION_TOGGLE_MUTE"
        const val ACTION_LEAVE = "com.qoro.voice.ACTION_LEAVE"
        const val ACTION_UPDATE_NOTIFICATION = "com.qoro.voice.ACTION_UPDATE_NOTIFICATION"

        private val isRunning = AtomicBoolean(false)

        fun hasRecordAudioPermission(context: Context): Boolean {
            return ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.RECORD_AUDIO,
            ) == PackageManager.PERMISSION_GRANTED
        }

        fun start(context: Context): Boolean {
            if (!hasRecordAudioPermission(context)) {
                return false
            }
            val intent = Intent(context, VoiceForegroundService::class.java).setAction(ACTION_START)
            return runCatching {
                ContextCompat.startForegroundService(context, intent)
            }.onFailure { err ->
                Log.e(TAG, "Unable to start VoiceForegroundService", err)
            }.isSuccess
        }

        fun stop(context: Context) {
            isRunning.set(false)
            runCatching {
                context.stopService(Intent(context, VoiceForegroundService::class.java))
            }
        }

        fun updateNotificationIfRunning(context: Context) {
            if (!isRunning.get()) return
            runCatching {
                createNotificationChannel(context)
                val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
                nm.notify(NOTIFICATION_ID, buildNotification(context))
            }
        }

        private fun createNotificationChannel(context: Context) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Qoro Sesli Sohbet",
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = "Oyun sirasinda kesintisiz ses baglantisi"
                setShowBadge(false)
            }
            val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            nm.createNotificationChannel(channel)
        }

        private fun buildNotification(context: Context): Notification {
            val state = QoroSessionHolder.uiState.value
            val openAppIntent = PendingIntent.getActivity(
                context,
                0,
                Intent(context, MainActivity::class.java).apply {
                    flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                },
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )

            val muteIntent = PendingIntent.getService(
                context,
                1,
                Intent(context, VoiceForegroundService::class.java).setAction(ACTION_TOGGLE_MUTE),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )

            val leaveIntent = PendingIntent.getService(
                context,
                2,
                Intent(context, VoiceForegroundService::class.java).setAction(ACTION_LEAVE),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )

            val muteLabel = if (state.selfMuted) "Mikrofonu Ac" else "Sustur"
            val roomLabel = state.roomSnapshot?.roomCode?.takeIf { it.isNotBlank() } ?: "Baglaniyor"

            return NotificationCompat.Builder(context, CHANNEL_ID)
                .setSmallIcon(com.qoro.voice.R.drawable.ic_stat_qoro)
                .setContentTitle("Qoro • Oda $roomLabel")
                .setContentText("${state.activeProfile.title} • ${state.transportMode}")
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setContentIntent(openAppIntent)
                .addAction(0, muteLabel, muteIntent)
                .addAction(0, "Odadan Cik", leaveIntent)
                .build()
        }
    }
}
