package com.qoro.voice.ui

import android.content.Context
import android.content.Intent
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.qoro.voice.audio.AudioProfile
import com.qoro.voice.audio.AudioProfileAdvisor
import com.qoro.voice.audio.HardwareInspection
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

data class QoroUiState(
    val serverAddr: String = "",
    val serverSecret: String = "",
    val displayName: String = "Oyuncu",
    val roomCodeInput: String = "",
    val pinInput: String = "",
    val connectionState: ConnectionState = ConnectionState.DISCONNECTED,
    val statusMessage: String = "Hazir",
    val transportMode: TransportMode = TransportMode.DISCONNECTED,
    val roomSnapshot: RoomSnapshot? = null,
    val stats: EngineStats = EngineStats(0u, 0u, 0f, 0f, TransportMode.DISCONNECTED),
    val rmsDb: Float = -96f,
    val speaking: Boolean = false,
    val selfMuted: Boolean = false,
    val pttPressed: Boolean = false,
    val settings: AudioSettings = defaultAudioSettings(),
    val activeProfile: AudioProfile = AudioProfile.SPEAKER_SAFE_GAME,
    val hardware: HardwareInspection? = null,
    val floatingPttEnabled: Boolean = false,
    val lastError: String? = null,
)

/**
 * Single process-wide controller bridging Compose UI, ForegroundService, and FloatingPttService.
 */
object QoroSessionHolder {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private val _uiState = MutableStateFlow(QoroUiState())
    val uiState: StateFlow<QoroUiState> = _uiState.asStateFlow()

    private var engine: QoroEngine? = null
    private var advisor: AudioProfileAdvisor? = null
    private var activeServerHost: String = ""
    private var activeServerSecret: String = ""
    private var activePin: String? = null

    private val KEY_HOST = stringPreferencesKey("host")
    private val KEY_SECRET = stringPreferencesKey("secret")
    private val KEY_SECRET_ENC = stringPreferencesKey("secret_enc")
    private val KEY_NAME = stringPreferencesKey("name")

    fun init(context: Context) {
        val appCtx = context.applicationContext
        if (advisor == null) {
            advisor = AudioProfileAdvisor(appCtx)
        }
        refreshHardware(appCtx)
        scope.launch {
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
                        prefs[KEY_SECRET_ENC] = encrypted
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
            _uiState.update { it.copy(lastError = "Davet linki gecersiz: ${e.message}") }
        }
    }

    fun currentInviteUri(): String? {
        val snap = _uiState.value.roomSnapshot ?: return null
        if (activeServerHost.isBlank() || snap.roomCode.isBlank()) return null
        return buildInviteUri(activeServerHost, activeServerSecret, snap.roomCode, activePin)
    }

    fun refreshHardware(context: Context) {
        val adv = advisor ?: AudioProfileAdvisor(context.applicationContext).also { advisor = it }
        val inspection = adv.inspectHardware()
        _uiState.update { it.copy(hardware = inspection) }
    }

    fun createRoom(context: Context) {
        connect(context, create = true)
    }

    fun joinRoom(context: Context) {
        connect(context, create = false)
    }

    private fun connect(context: Context, create: Boolean) {
        val appCtx = context.applicationContext
        val st = _uiState.value
        val host = st.serverAddr.trim()
        val secret = st.serverSecret.trim()
        val name = st.displayName.trim().ifEmpty { "Oyuncu" }
        val pin = st.pinInput.trim().ifEmpty { null }
        val code = st.roomCodeInput.trim().uppercase()

        if (host.isEmpty() || secret.isEmpty()) {
            _uiState.update { it.copy(lastError = "Sunucu adresi ve erisim anahtari gerekli") }
            return
        }
        if (!create && code.isEmpty()) {
            _uiState.update { it.copy(lastError = "Katilmak icin oda kodu girin") }
            return
        }

        scope.launch {
            appCtx.prefs.edit { prefs ->
                prefs[KEY_HOST] = host
                prefs[KEY_SECRET_ENC] = SecureSecretStore.encrypt(secret)
                prefs.remove(KEY_SECRET)
                prefs[KEY_NAME] = name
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
                    lastError = null,
                )
            }

            eng.updateSettings(preparedSettings)
            adv.applyProfile(eng.audioHandle().toLong(), chosenProfile, inspection)
            VoiceForegroundService.start(appCtx)
            if (st.floatingPttEnabled) {
                FloatingPttService.start(appCtx)
            }

            try {
                if (create) {
                    eng.createRoom(host, secret, name, pin, 8u)
                } else {
                    eng.joinRoom(host, secret, code, pin, name)
                }
            } catch (e: Throwable) {
                _uiState.update { it.copy(lastError = e.message ?: "Baglanti hatasi") }
            }
        }
    }

    fun leaveRoom(context: Context) {
        val appCtx = context.applicationContext
        engine?.leaveRoom()
        advisor?.resetAudioRouting()
        VoiceForegroundService.stop(appCtx)
        FloatingPttService.stop(appCtx)
        _uiState.update {
            it.copy(
                connectionState = ConnectionState.DISCONNECTED,
                transportMode = TransportMode.DISCONNECTED,
                statusMessage = "Odadan cikildi",
                roomSnapshot = null,
                selfMuted = false,
                pttPressed = false,
                speaking = false,
            )
        }
    }

    fun switchProfile(context: Context, profile: AudioProfile) {
        val appCtx = context.applicationContext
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
            eng.updateSettings(updatedSettings)
            adv.applyProfile(eng.audioHandle().toLong(), profile, inspection)
        }
        scope.launch {
            adv.saveProfilePreference(inspection.deviceKey, profile)
        }
        if (_uiState.value.connectionState != ConnectionState.DISCONNECTED) {
            appCtx.startService(
                Intent(appCtx, VoiceForegroundService::class.java)
                    .setAction(VoiceForegroundService.ACTION_UPDATE_NOTIFICATION),
            )
        }
    }

    fun onHardwareDevicesChanged(context: Context) {
        val appCtx = context.applicationContext
        val adv = advisor ?: return
        val inspection = adv.inspectHardware()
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
            engine?.let { eng ->
                eng.updateSettings(updatedSettings)
                adv.applyProfile(eng.audioHandle().toLong(), preferred, inspection)
            }
        }
    }

    fun updateAudioSettings(newSettings: AudioSettings) {
        val profile = _uiState.value.activeProfile
        val synced = applyProfileFlagsToSettings(newSettings, profile)
        _uiState.update { it.copy(settings = synced) }
        engine?.updateSettings(synced)
    }

    fun toggleSelfMute() {
        val next = !_uiState.value.selfMuted
        _uiState.update { it.copy(selfMuted = next) }
        engine?.setSelfMuted(next)
    }

    fun setPttActive(active: Boolean) {
        _uiState.update { it.copy(pttPressed = active) }
        engine?.setPttActive(active)
    }

    fun setPeerVolume(peerId: UShort, percent: UInt) {
        engine?.setPeerVolume(peerId, percent)
    }

    fun setPeerMuted(peerId: UShort, muted: Boolean) {
        engine?.setPeerMuted(peerId, muted)
    }

    fun setUiVisible(visible: Boolean) {
        engine?.setUiVisible(visible)
    }

    fun setFloatingPttEnabled(context: Context, enabled: Boolean) {
        _uiState.update { it.copy(floatingPttEnabled = enabled) }
        if (enabled && _uiState.value.connectionState != ConnectionState.DISCONNECTED) {
            FloatingPttService.start(context.applicationContext)
        } else {
            FloatingPttService.stop(context.applicationContext)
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
                _uiState.update { it.copy(connectionState = state, statusMessage = message) }
            }

            override fun onRoomUpdated(snapshot: RoomSnapshot) {
                _uiState.update { it.copy(roomSnapshot = snapshot) }
            }

            override fun onTransportChanged(mode: TransportMode) {
                _uiState.update { it.copy(transportMode = mode) }
            }

            override fun onAudioMeter(rmsDb: Float, speaking: Boolean) {
                _uiState.update { it.copy(rmsDb = rmsDb, speaking = speaking) }
            }

            override fun onStats(stats: EngineStats) {
                _uiState.update { it.copy(stats = stats) }
            }

            override fun onError(message: String) {
                _uiState.update { it.copy(lastError = message) }
            }
        })
        engine = eng
        return eng
    }
}
