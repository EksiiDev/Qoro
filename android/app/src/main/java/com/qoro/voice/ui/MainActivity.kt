package com.qoro.voice.ui

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Surface
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.core.content.ContextCompat
import com.qoro.voice.ui.theme.QoroColors
import com.qoro.voice.ui.theme.QoroTheme
import uniffi.qoro_core.ConnectionState

class MainActivity : ComponentActivity() {
    private var pendingConnectAction: (() -> Unit)? = null

    private val permissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { results ->
        val micGranted = results[Manifest.permission.RECORD_AUDIO] == true ||
            ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        val pending = pendingConnectAction
        pendingConnectAction = null
        if (micGranted && pending != null) {
            pending()
        } else if (!micGranted && pending != null) {
            QoroSessionHolder.reportError("Mikrofon izni verilmedi. Ayarlardan Qoro için mikrofon iznini açın.")
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        val canvasArgb = 0xFF11111B.toInt()
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(canvasArgb),
            navigationBarStyle = SystemBarStyle.dark(canvasArgb),
        )
        super.onCreate(savedInstanceState)
        QoroSessionHolder.init(this)
        handleIncomingIntent(intent)
        requestAudioPermissions()

        setContent {
            QoroTheme {
                Surface(
                    color = QoroColors.Canvas,
                    modifier = Modifier
                        .fillMaxSize()
                        .windowInsetsPadding(WindowInsets.safeDrawing),
                ) {
                    val state by QoroSessionHolder.uiState.collectAsState()
                    var showSettings by remember { mutableStateOf(false) }

                    BackHandler(enabled = showSettings) {
                        showSettings = false
                    }

                    val inRoom = state.connectionState == ConnectionState.CONNECTED ||
                        state.connectionState == ConnectionState.RECONNECTING

                    when {
                        showSettings -> AudioSettingsScreen(
                            state = state,
                            onBack = { showSettings = false },
                        )
                        inRoom -> RoomScreen(
                            state = state,
                            onOpenSettings = { showSettings = true },
                        )
                        else -> ConnectScreen(
                            state = state,
                            onOpenSettings = { showSettings = true },
                            onRequestMicAndRetry = { retryAction ->
                                pendingConnectAction = retryAction
                                requestAudioPermissions()
                            },
                        )
                    }
                }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        QoroSessionHolder.setUiVisible(true)
        QoroSessionHolder.refreshHardware(this)
    }

    override fun onStop() {
        super.onStop()
        QoroSessionHolder.setUiVisible(false)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIncomingIntent(intent)
    }

    private fun handleIncomingIntent(intent: Intent?) {
        val uri = intent?.dataString ?: return
        if (uri.startsWith("qoro://join?")) {
            QoroSessionHolder.applyInviteUri(uri)
        }
    }

    private fun requestAudioPermissions() {
        val needed = mutableListOf(Manifest.permission.RECORD_AUDIO)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            needed += Manifest.permission.BLUETOOTH_CONNECT
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            needed += Manifest.permission.POST_NOTIFICATIONS
        }
        val missing = needed.filter {
            ContextCompat.checkSelfPermission(this, it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isNotEmpty()) {
            runCatching { permissionLauncher.launch(missing.toTypedArray()) }
        }
    }
}
