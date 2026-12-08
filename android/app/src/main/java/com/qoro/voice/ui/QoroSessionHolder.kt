package com.qoro.voice.ui

import android.content.Context
import android.util.Log
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.qoro.voice.audio.AudioProfile
import com.qoro.voice.audio.AudioProfileAdvisor
import com.qoro.voice.audio.HardwareInspection
import com.qoro.voice.audio.OboeNativeBridge
import com.qoro.voice.audio.SecureSecretStore
import com.qoro.voice.audio.VoiceForegroundService
import com.qoro.voice.overlay.FloatingPttService
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.qoro_core.AudioSettings
import uniffi.qoro_core.ConnectionState
import uniffi.qoro_core.EngineEventCallback
import uniffi.qoro_core.EngineStats
import uniffi.qoro_core.FrameDuration
import uniffi.qoro_core.QoroEngine
import uniffi.qoro_core.RoomSnapshot
import uniffi.qoro_core.TalkMode
import uniffi.qoro_core.TransportMode
import uniffi.qoro_core.buildInviteUri
import uniffi.qoro_core.defaultAudioSettings
import uniffi.qoro_core.parseInviteUri

private val Context.prefs by preferencesDataStore(name = "qoro_conn_prefs")

private fun safeDefaultAudioSettings(): AudioSettings {
    return runCatching { defaultAudioSettings() }.getOrElse {
        AudioSettings(
            bitrateKbps = 36u,
            complexity = 4u.toUByte(),
            frameDuration = FrameDuration.MS20,
            talkMode = TalkMode.VOICE_ACTIVITY,
            vadThresholdDb = -42f,
            vadHangoverMs = 250u,
            dtxEnabled = true,
            fecEnabled = true,
            noiseSuppressionEnabled = true,
            softwareAecEnabled = false,
            micEnhancerEnabled = false,
            audioCuesEnabled = true,
        )
    }
}

data class QoroUiState(
    val serverAddr: String = "",
    val serverSecret: String = "",
    val displayName: String = "Oyuncu",
    val roomCodeInput: String = "",
    val pinInput: String = "",
    val connectionState: ConnectionState = ConnectionState.DISCONNECTED,
    val statusMessage: String = "Hazır",
    val transportMode: TransportMode = TransportMode.DISCONNECTED,
    val roomSnapshot: RoomSnapshot? = null,
    val stats: EngineStats = EngineStats(0u, 0u, 0f, 0f, TransportMode.DISCONNECTED),
    val rmsDb: Float = -96f,
    val speaking: Boolean = false,
    val selfMuted: Boolean = false,
    val pttPressed: Boolean = false,
    val settings: AudioSettings = safeDefaultAudioSettings(),
    val activeProfile: AudioProfile = AudioProfile.SPEAKER_SAFE_GAME,
    val hardware: HardwareInspection? = null,
    val floatingPttEnabled: Boolean = false,
    val lastError: String? = null,
)

/**
 * Single process-wide controller bridging Compose UI, ForegroundService, and FloatingPttService.
 */
object QoroSessionHolder {
    private const val TAG = "QoroSession"
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private val _uiState = MutableStateFlow(QoroUiState())
    val uiState: StateFlow<QoroUiState> = _uiState.asStateFlow()

    private var appContext: Context? = null
    private var engine: QoroEngine? = null
    private var advisor: AudioProfileAdvisor? = null
    private var audioStarted: Boolean = false
    private var lastAppliedDeviceKey: String? = null
    private var activeServerHost: String = ""
    private var activeServerSecret: String = ""
    private var activePin: String? = null

    private val KEY_HOST = stringPreferencesKey("host")
    private val KEY_SECRET = stringPreferencesKey("secret")
    private val KEY_SECRET_ENC = stringPreferencesKey("secret_enc")
    private val KEY_NAME = stringPreferencesKey("name")

    fun init(context: Context) {
        val appCtx = context.applicationContext
        appContext = appCtx
        if (advisor == null) {
            advisor = AudioProfileAdvisor(appCtx)
        }
        refreshHardware(appCtx)
        scope.launch {
            runCatching {
                val data = appCtx.prefs.data.first()
                val savedHost = data[KEY_HOST] ?: ""
                val savedName = data[KEY_NAME] ?: "Oyuncu"
                val encSecret = data[KEY_SECRET_ENC] ?: ""
                val legacySecret = data[KEY_SECRET] ?: ""
                val savedSecret = when {
                    encSecret.isNotEmpty() -> SecureSecretStore.decrypt(encSecret)
                    legacySecret.isNotEmpty() -> {
                        val encrypted = SecureSecretStore.encrypt(legacySecret)
                        appCtx.prefs.edit { prefs ->
                            if (!encrypted.isNullOrEmpty()) {
                                prefs[KEY_SECRET_ENC] = encrypted
                            }
                            prefs.remove(KEY_SECRET)
                        }
                        legacySecret
                    }
                    else -> ""
                }
                _uiState.update {
                    if (it.serverAddr.isEmpty() && it.serverSecret.isEmpty()) {
                        it.copy(serverAddr = savedHost, serverSecret = savedSecret, displayName = savedName)
                    } else {
                        it
                    }
                }
            }.onFailure { err ->
                Log.w(TAG, "Failed loading saved preferences", err)
            }
        }
    }

    fun updateDraftFields(
        serverAddr: String? = null,
        serverSecret: String? = null,
        displayName: String? = null,
        roomCodeInput: String? = null,
        pinInput: String? = null,
    ) {
        _uiState.update {
            it.copy(
                serverAddr = serverAddr ?: it.serverAddr,
                serverSecret = serverSecret ?: it.serverSecret,
                displayName = displayName ?: it.displayName,
                roomCodeInput = roomCodeInput ?: it.roomCodeInput,
                pinInput = pinInput ?: it.pinInput,
                lastError = null,
            )
        }
    }

    fun reportError(message: String) {
        _uiState.update { it.copy(lastError = message) }
    }

    fun applyInviteUri(uri: String) {
        try {
            val info = parseInviteUri(uri)
            _uiState.update {
                it.copy(
                    serverAddr = info.host,
                    serverSecret = info.secret,
                    roomCodeInput = info.room,
                    pinInput = info.pin ?: "",
                    lastError = null,
                )
            }
        } catch (e: Throwable) {
            _uiState.update { it.copy(lastError = "Davet linki geçersiz: ${e.message ?: "hatalı biçim"}") }
        }
    }

    fun currentInviteUri(): String? {
        val snap = _uiState.value.roomSnapshot ?: return null
        if (activeServerHost.isBlank() || snap.roomCode.isBlank()) return null
        return runCatching {
            buildInviteUri(activeServerHost, activeServerSecret, snap.roomCode, activePin)
        }.getOrNull()
    }

    fun refreshHardware(context: Context) {
        val appCtx = context.applicationContext
        appContext = appCtx
        runCatching {
            val adv = advisor ?: AudioProfileAdvisor(appCtx).also { advisor = it }
            val inspection = adv.inspectHardware()
            _uiState.update { it.copy(hardware = inspection) }
        }
    }

    /**
     * Returns false if RECORD_AUDIO permission is missing so the UI can request it first.
     */
    fun createRoom(context: Context): Boolean = connect(context, create = true)

    fun joinRoom(context: Context): Boolean = connect(context, create = false)

    private fun connect(context: Context, create: Boolean): Boolean {
        val appCtx = context.applicationContext
        appContext = appCtx
        val st = _uiState.value
        val host = st.serverAddr.trim()
        val secret = st.serverSecret.trim()
        val name = st.displayName.trim().ifEmpty { "Oyuncu" }
        val pin = st.pinInput.trim().ifEmpty { null }
        val code = st.roomCodeInput.trim().uppercase()

        if (host.isEmpty() || secret.isEmpty()) {
            _uiState.update { it.copy(lastError = "Sunucu adresi ve erişim anahtarı gerekli") }
            return true
        }
        if (!create && code.isEmpty()) {
            _uiState.update { it.copy(lastError = "Katılmak için oda kodu girin") }
            return true
        }
        if (!VoiceForegroundService.hasRecordAudioPermission(appCtx)) {
            _uiState.update {
                it.copy(lastError = "Mikrofon izni gerekli. İzin isteğini onaylayıp tekrar deneyin.")
            }
            return false
        }

        scope.launch {
            try {
                runCatching {
                    val encrypted = SecureSecretStore.encrypt(secret)
                    appCtx.prefs.edit { prefs ->
                        prefs[KEY_HOST] = host
                        if (!encrypted.isNullOrEmpty()) {
                            prefs[KEY_SECRET_ENC] = encrypted
                        }
                        prefs.remove(KEY_SECRET)
                        prefs[KEY_NAME] = name
                    }
                }

                val adv = advisor ?: AudioProfileAdvisor(appCtx).also { advisor = it }
                val inspection = adv.inspectHardware()
                val chosenProfile = adv.resolveInitialProfile(inspection)

                val preparedSettings = applyProfileFlagsToSettings(st.settings, chosenProfile)
                val eng = ensureEngine(preparedSettings)

                activeServerHost = host
                activeServerSecret = secret
                activePin = pin

                _uiState.update {
                    it.copy(
                        hardware = inspection,
                        activeProfile = chosenProfile,
                        settings = preparedSettings,
                        connectionState = ConnectionState.CONNECTING,
                        statusMessage = "Sunucuya bağlanılıyor...",
                        lastError = null,
                    )
                }

                eng.updateSettings(preparedSettings)

                if (create) {
                    eng.createRoom(host, secret, name, pin, 8u)
                } else {
                    eng.joinRoom(host, secret, code, pin, name)
                }
            } catch (t: Throwable) {
                Log.e(TAG, "Connect failed cleanly", t)
                stopAudioAndServices(appCtx)
                _uiState.update {
                    it.copy(
                        connectionState = ConnectionState.DISCONNECTED,
                        transportMode = TransportMode.DISCONNECTED,
                        statusMessage = "Bağlantı başarısız",
                        roomSnapshot = null,
                        lastError = t.message ?: "Bağlantı başlatılamadı",
                    )
                }
            }
        }
        return true
    }

    fun cancelConnect(context: Context) {
        leaveRoom(context, status = "Bağlantı iptal edildi")
    }

    fun leaveRoom(context: Context, status: String = "Odadan çıkıldı") {
        val appCtx = context.applicationContext
        appContext = appCtx
        runCatching { engine?.leaveRoom() }
        stopAudioAndServices(appCtx)
        _uiState.update {
            it.copy(
                connectionState = ConnectionState.DISCONNECTED,
                transportMode = TransportMode.DISCONNECTED,
                statusMessage = status,
                roomSnapshot = null,
                selfMuted = false,
                pttPressed = false,
                speaking = false,
            )
        }
    }

    private fun startAudioAndServicesIfNeeded() {
        val appCtx = appContext ?: return
        val eng = engine ?: return
        if (audioStarted) return

        val adv = advisor ?: AudioProfileAdvisor(appCtx).also { advisor = it }
        val inspection = _uiState.value.hardware ?: adv.inspectHardware()
        val profile = _uiState.value.activeProfile

        val oboeOk = adv.applyProfile(eng.audioHandle().toLong(), profile, inspection)
        lastAppliedDeviceKey = inspection.deviceKey
        audioStarted = true

        if (!oboeOk) {
            val detail = OboeNativeBridge.lastLoadError?.let { " ($it)" } ?: ""
            _uiState.update {
                it.copy(lastError = "Ses akışı başlatılamadı$detail. Mikrofon iznini kontrol edin.")
            }
        }

        VoiceForegroundService.start(appCtx)
        if (_uiState.value.floatingPttEnabled) {
            FloatingPttService.start(appCtx)
        }
    }

    private fun stopAudioAndServices(appCtx: Context) {
        audioStarted = false
        lastAppliedDeviceKey = null
        runCatching { advisor?.resetAudioRouting() }
        VoiceForegroundService.stop(appCtx)
        FloatingPttService.stop(appCtx)
    }

    fun switchProfile(context: Context, profile: AudioProfile) {
        val appCtx = context.applicationContext
        appContext = appCtx
        val adv = advisor ?: AudioProfileAdvisor(appCtx).also { advisor = it }
        val inspection = adv.inspectHardware()
        val updatedSettings = applyProfileFlagsToSettings(_uiState.value.settings, profile)

        _uiState.update {
            it.copy(
                hardware = inspection,
                activeProfile = profile,
                settings = updatedSettings,
            )
        }

        engine?.let { eng ->
            runCatching { eng.updateSettings(updatedSettings) }
            if (audioStarted) {
                val ok = adv.applyProfile(eng.audioHandle().toLong(), profile, inspection)
                lastAppliedDeviceKey = inspection.deviceKey
                if (!ok) {
                    _uiState.update { it.copy(lastError = "Ses profili uygulanamadı") }
                }
            }
        }
        scope.launch {
            adv.saveProfilePreference(inspection.deviceKey, profile)
        }
        VoiceForegroundService.updateNotificationIfRunning(appCtx)
    }

    fun onHardwareDevicesChanged(context: Context) {
        val appCtx = context.applicationContext
        appContext = appCtx
        val adv = advisor ?: return
        val inspection = adv.inspectHardware()
        if (inspection.deviceKey == lastAppliedDeviceKey) {
            _uiState.update { it.copy(hardware = inspection) }
            return
        }
        scope.launch {
            val preferred = adv.resolveInitialProfile(inspection)
            val updatedSettings = applyProfileFlagsToSettings(_uiState.value.settings, preferred)
            _uiState.update {
                it.copy(
                    hardware = inspection,
                    activeProfile = preferred,
                    settings = updatedSettings,
                )
            }
            if (audioStarted) {
                engine?.let { eng ->
                    runCatching { eng.updateSettings(updatedSettings) }
                    adv.applyProfile(eng.audioHandle().toLong(), preferred, inspection)
                    lastAppliedDeviceKey = inspection.deviceKey
                }
                VoiceForegroundService.updateNotificationIfRunning(appCtx)
            }
        }
    }

    fun updateAudioSettings(newSettings: AudioSettings) {
        _uiState.update { it.copy(settings = newSettings) }
        runCatching { engine?.updateSettings(newSettings) }
    }

    fun toggleSelfMute() {
        val next = !_uiState.value.selfMuted
        _uiState.update { it.copy(selfMuted = next) }
        runCatching { engine?.setSelfMuted(next) }
        appContext?.let { VoiceForegroundService.updateNotificationIfRunning(it) }
    }

    fun setPttActive(active: Boolean) {
        _uiState.update { it.copy(pttPressed = active) }
        runCatching { engine?.setPttActive(active) }
    }

    fun setPeerVolume(peerId: UShort, percent: UInt) {
        runCatching { engine?.setPeerVolume(peerId, percent) }
    }

    fun setPeerMuted(peerId: UShort, muted: Boolean) {
        runCatching { engine?.setPeerMuted(peerId, muted) }
    }

    fun setUiVisible(visible: Boolean) {
        runCatching { engine?.setUiVisible(visible) }
    }

    fun setFloatingPttEnabled(context: Context, enabled: Boolean) {
        val appCtx = context.applicationContext
        appContext = appCtx
        _uiState.update { it.copy(floatingPttEnabled = enabled) }
        if (enabled && audioStarted) {
            FloatingPttService.start(appCtx)
        } else {
            FloatingPttService.stop(appCtx)
        }
    }

    private fun applyProfileFlagsToSettings(base: AudioSettings, profile: AudioProfile): AudioSettings {
        return base.copy(
            softwareAecEnabled = (profile == AudioProfile.SPEAKER_SAFE_GAME),
            micEnhancerEnabled = (profile == AudioProfile.BT_STEREO_GAMING),
        )
    }

    private fun ensureEngine(settings: AudioSettings): QoroEngine {
        engine?.let { return it }
        val eng = QoroEngine(settings)
        eng.setEventCallback(object : EngineEventCallback {
            override fun onConnectionState(state: ConnectionState, message: String) {
                runCatching {
                    _uiState.update { current ->
                        current.copy(
                            connectionState = state,
                            statusMessage = message,
                            roomSnapshot = if (state == ConnectionState.DISCONNECTED) null else current.roomSnapshot,
                        )
                    }
                    scope.launch(Dispatchers.Main) {
                        when (state) {
                            ConnectionState.CONNECTED -> startAudioAndServicesIfNeeded()
                            ConnectionState.DISCONNECTED -> appContext?.let { stopAudioAndServices(it) }
                            else -> {}
                        }
                    }
                }
            }

            override fun onRoomUpdated(snapshot: RoomSnapshot) {
                runCatching {
                    _uiState.update { it.copy(roomSnapshot = snapshot) }
                    scope.launch(Dispatchers.Main) {
                        appContext?.let { VoiceForegroundService.updateNotificationIfRunning(it) }
                    }
                }
            }

            override fun onTransportChanged(mode: TransportMode) {
                runCatching {
                    _uiState.update { it.copy(transportMode = mode) }
                    scope.launch(Dispatchers.Main) {
                        appContext?.let { VoiceForegroundService.updateNotificationIfRunning(it) }
                    }
                }
            }

            override fun onAudioMeter(rmsDb: Float, speaking: Boolean) {
                runCatching {
                    val safeRms = if (rmsDb.isFinite()) rmsDb else -96f
                    _uiState.update { it.copy(rmsDb = safeRms, speaking = speaking) }
                }
            }

            override fun onStats(stats: EngineStats) {
                runCatching { _uiState.update { it.copy(stats = stats) } }
            }

            override fun onError(message: String) {
                runCatching { _uiState.update { it.copy(lastError = message) } }
            }
        })
        engine = eng
        return eng
    }
}
