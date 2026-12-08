package com.qoro.voice.audio

enum class AudioProfile(
    val nativeId: Int,
    val title: String,
    val summary: String,
    val hasMonoWarning: Boolean,
) {
    WIRED_USB(
        nativeId = 0,
        title = "Kablolu / USB-C / 2.4GHz",
        summary = "48kHz Stereo Oyun + Kulaklik Mic • %0 Camurlasma • %0 Yanki",
        hasMonoWarning = false,
    ),
    BT_LE_AUDIO(
        nativeId = 1,
        title = "BT LE Audio (LC3)",
        summary = "Stereo Oyun + Kulaklik Mic • %0 Camurlasma • Android 13+",
        hasMonoWarning = false,
    ),
    BT_STEREO_GAMING(
        nativeId = 2,
        title = "BT Stereo Oyun Modu",
        summary = "A2DP Stereo Oyun + Telefon Mic (+EQ) • %0 Camurlasma",
        hasMonoWarning = false,
    ),
    SPEAKER_SAFE_GAME(
        nativeId = 3,
        title = "Hoparlor Saf Oyun Sesi",
        summary = "Stereo Hoparlor (%0 Camurlasma) + Rust Yazilimsal AEC",
        hasMonoWarning = false,
    ),
    SPEAKER_OS_AEC(
        nativeId = 4,
        title = "Hoparlor Maks. Yanki Engelleyici",
        summary = "Donanimsal OS AEC • Yuksek seste oyun sesini bozabilir",
        hasMonoWarning = true,
    ),
    BT_CLASSIC_HFP(
        nativeId = 5,
        title = "BT Klasik Kulaklik Mic (HFP)",
        summary = "Kulaklik Mic • Uyari: Oyun sesi 16kHz MONO olur",
        hasMonoWarning = true,
    ),
}

data class AudioProfileOption(
    val profile: AudioProfile,
    val supported: Boolean,
    val recommended: Boolean,
    val detail: String,
)

data class HardwareInspection(
    val deviceKey: String,
    val deviceLabel: String,
    val recommendedProfile: AudioProfile,
    val options: List<AudioProfileOption>,
    val builtInMicId: Int,
    val wiredOutId: Int,
    val wiredInId: Int,
    val bleHeadsetId: Int,
    val btA2dpOutId: Int,
    val btScoId: Int,
    val speakerId: Int,
)
