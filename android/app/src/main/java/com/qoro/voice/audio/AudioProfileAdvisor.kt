package com.qoro.voice.audio

import android.content.Context
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.util.Log
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map

private val Context.profileStore by preferencesDataStore(name = "qoro_audio_profiles")

/**
 * Inspects live Android audio hardware, recommends the optimal non-muddying profile,
 * remembers per-device user overrides, and hot-swaps Oboe without dropping the room.
 */
class AudioProfileAdvisor(private val context: Context) {
    private val audioManager = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager

    fun inspectHardware(): HardwareInspection {
        val inputs = runCatching { audioManager.getDevices(AudioManager.GET_DEVICES_INPUTS) }
            .getOrDefault(emptyArray())
        val outputs = runCatching { audioManager.getDevices(AudioManager.GET_DEVICES_OUTPUTS) }
            .getOrDefault(emptyArray())
        val commDevices = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            runCatching { audioManager.availableCommunicationDevices }.getOrDefault(emptyList())
        } else {
            emptyList()
        }

        val builtInMic = inputs.firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_MIC }
        val wiredOut = outputs.firstOrNull {
            it.type == AudioDeviceInfo.TYPE_WIRED_HEADSET ||
                it.type == AudioDeviceInfo.TYPE_WIRED_HEADPHONES ||
                it.type == AudioDeviceInfo.TYPE_USB_HEADSET ||
                it.type == AudioDeviceInfo.TYPE_USB_DEVICE
        }
        val wiredIn = inputs.firstOrNull {
            it.type == AudioDeviceInfo.TYPE_WIRED_HEADSET ||
                it.type == AudioDeviceInfo.TYPE_USB_HEADSET ||
                it.type == AudioDeviceInfo.TYPE_USB_DEVICE
        }

        val bleHeadset = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            commDevices.firstOrNull { it.type == AudioDeviceInfo.TYPE_BLE_HEADSET }
                ?: outputs.firstOrNull { it.type == AudioDeviceInfo.TYPE_BLE_HEADSET }
        } else {
            null
        }

        val btA2dp = outputs.firstOrNull { it.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP }
        val btSco = commDevices.firstOrNull { it.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO }
            ?: outputs.firstOrNull { it.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO }
        val speaker = commDevices.firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }
            ?: outputs.firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }

        val hasWired = wiredOut != null
        val hasBle = bleHeadset != null
        val hasClassicBt = btA2dp != null || btSco != null

        val (deviceKey, deviceLabel, recommended) = when {
            hasWired -> Triple(
                "wired:${wiredOut?.productName ?: "headset"}",
                wiredOut?.productName?.toString() ?: "Kablolu / USB-C Kulaklik",
                AudioProfile.WIRED_USB,
            )
            hasBle -> Triple(
                "ble:${bleHeadset?.productName ?: "headset"}",
                "${bleHeadset?.productName ?: "Bluetooth"} (LE Audio)",
                AudioProfile.BT_LE_AUDIO,
            )
            hasClassicBt -> Triple(
                "bt:${(btA2dp ?: btSco)?.productName ?: "headset"}",
                (btA2dp ?: btSco)?.productName?.toString() ?: "Bluetooth Kulaklik",
                AudioProfile.BT_STEREO_GAMING,
            )
            else -> Triple(
                "speaker",
                "Telefon Hoparloru",
                AudioProfile.SPEAKER_SAFE_GAME,
            )
        }

        val options = listOf(
            AudioProfileOption(
                profile = AudioProfile.WIRED_USB,
                supported = hasWired,
                recommended = recommended == AudioProfile.WIRED_USB,
                detail = if (hasWired) "Kablolu/USB hazir" else "Kablolu kulaklik takili degil",
            ),
            AudioProfileOption(
                profile = AudioProfile.BT_LE_AUDIO,
                supported = hasBle,
                recommended = recommended == AudioProfile.BT_LE_AUDIO,
                detail = when {
                    Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU -> "Android 13+ gerektirir"
                    hasBle -> "LC3 Stereo + Kulaklik Mic aktif"
                    else -> "LE Audio kulaklik bagli degil"
                },
            ),
            AudioProfileOption(
                profile = AudioProfile.BT_STEREO_GAMING,
                supported = hasClassicBt || hasBle,
                recommended = recommended == AudioProfile.BT_STEREO_GAMING,
                detail = if (hasClassicBt || hasBle) {
                    "Oyun sesi A2DP Stereo kalir, telefon mic kullanilir"
                } else {
                    "Bluetooth kulaklik bagli degil"
                },
            ),
            AudioProfileOption(
                profile = AudioProfile.SPEAKER_SAFE_GAME,
                supported = true,
                recommended = recommended == AudioProfile.SPEAKER_SAFE_GAME,
                detail = "MODE_NORMAL stereo hoparlor + Rust yazilimsal AEC",
            ),
            AudioProfileOption(
                profile = AudioProfile.SPEAKER_OS_AEC,
                supported = true,
                recommended = false,
                detail = "Sistem donanimsal AEC (MODE_IN_COMMUNICATION)",
            ),
            AudioProfileOption(
                profile = AudioProfile.BT_CLASSIC_HFP,
                supported = btSco != null,
                recommended = false,
                detail = if (btSco != null) {
                    "Kulaklik mikrofonu (Bluetooth kisa bant 16kHz mono)"
                } else {
                    "Klasik BT HFP kulaklik bagli degil"
                },
            ),
        )

        return HardwareInspection(
            deviceKey = deviceKey,
            deviceLabel = deviceLabel,
            recommendedProfile = recommended,
            options = options,
            builtInMicId = builtInMic?.id ?: 0,
            wiredOutId = wiredOut?.id ?: 0,
            wiredInId = wiredIn?.id ?: (builtInMic?.id ?: 0),
            bleHeadsetId = bleHeadset?.id ?: 0,
            btA2dpOutId = btA2dp?.id ?: 0,
            btScoId = btSco?.id ?: 0,
            speakerId = speaker?.id ?: 0,
        )
    }

    suspend fun resolveInitialProfile(inspection: HardwareInspection): AudioProfile {
        val prefKey = stringPreferencesKey("device_${inspection.deviceKey}")
        val savedName = runCatching {
            context.profileStore.data.map { it[prefKey] }.first()
        }.getOrNull()
        val saved = savedName?.let { name -> AudioProfile.entries.firstOrNull { it.name == name } }
        val isSupported = saved != null && inspection.options.any { it.profile == saved && it.supported }
        return if (isSupported) saved!! else inspection.recommendedProfile
    }

    suspend fun saveProfilePreference(deviceKey: String, profile: AudioProfile) {
        val prefKey = stringPreferencesKey("device_$deviceKey")
        runCatching {
            context.profileStore.edit { prefs ->
                prefs[prefKey] = profile.name
            }
        }
    }

    /**
     * Applies Android routing for `profile` and starts/restarts Oboe without dropping UDP.
     */
    @Suppress("DEPRECATION")
    fun applyProfile(
        engineHandle: Long,
        profile: AudioProfile,
        inspection: HardwareInspection,
    ): Boolean {
        OboeNativeBridge.safeStop()

        var inDevId = 0
        var outDevId = 0

        runCatching {
            when (profile) {
                AudioProfile.WIRED_USB -> {
                    clearCommDevice()
                    audioManager.mode = AudioManager.MODE_NORMAL
                    inDevId = inspection.wiredInId
                    outDevId = inspection.wiredOutId
                }
                AudioProfile.BT_LE_AUDIO -> {
                    // CRITICAL: NEVER call startBluetoothSco() for LE Audio!
                    audioManager.mode = AudioManager.MODE_IN_COMMUNICATION
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        val ble = audioManager.availableCommunicationDevices
                            .firstOrNull { it.type == AudioDeviceInfo.TYPE_BLE_HEADSET }
                        if (ble != null) {
                            runCatching { audioManager.setCommunicationDevice(ble) }
                        }
                    }
                    inDevId = inspection.bleHeadsetId
                    outDevId = inspection.bleHeadsetId
                }
                AudioProfile.BT_STEREO_GAMING -> {
                    clearCommDevice()
                    audioManager.mode = AudioManager.MODE_NORMAL
                    // Force built-in phone mic so A2DP Stereo output never drops to HFP
                    inDevId = inspection.builtInMicId
                    outDevId = inspection.btA2dpOutId
                }
                AudioProfile.SPEAKER_SAFE_GAME -> {
                    clearCommDevice()
                    audioManager.mode = AudioManager.MODE_NORMAL
                    inDevId = inspection.builtInMicId
                    outDevId = inspection.speakerId
                }
                AudioProfile.SPEAKER_OS_AEC -> {
                    audioManager.mode = AudioManager.MODE_IN_COMMUNICATION
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        val spk = audioManager.availableCommunicationDevices
                            .firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }
                        if (spk != null) {
                            runCatching { audioManager.setCommunicationDevice(spk) }
                        }
                    } else {
                        audioManager.isSpeakerphoneOn = true
                    }
                    inDevId = inspection.builtInMicId
                    outDevId = inspection.speakerId
                }
                AudioProfile.BT_CLASSIC_HFP -> {
                    audioManager.mode = AudioManager.MODE_IN_COMMUNICATION
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        val sco = audioManager.availableCommunicationDevices
                            .firstOrNull { it.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO }
                        if (sco != null) {
                            runCatching { audioManager.setCommunicationDevice(sco) }
                        }
                    } else {
                        audioManager.startBluetoothSco()
                        audioManager.isBluetoothScoOn = true
                    }
                    inDevId = inspection.btScoId
                    outDevId = inspection.btScoId
                }
            }
        }.onFailure { err ->
            Log.w(TAG, "AudioManager routing warning for $profile", err)
        }

        return OboeNativeBridge.safeStart(engineHandle, profile.nativeId, inDevId, outDevId)
    }

    @Suppress("DEPRECATION")
    fun resetAudioRouting() {
        OboeNativeBridge.safeStop()
        clearCommDevice()
        runCatching { audioManager.mode = AudioManager.MODE_NORMAL }
    }

    @Suppress("DEPRECATION")
    private fun clearCommDevice() {
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                audioManager.clearCommunicationDevice()
            } else {
                if (audioManager.isBluetoothScoOn) {
                    audioManager.stopBluetoothSco()
                    audioManager.isBluetoothScoOn = false
                }
                audioManager.isSpeakerphoneOn = false
            }
        }
    }

    companion object {
        private const val TAG = "QoroAudioAdvisor"
    }
}
