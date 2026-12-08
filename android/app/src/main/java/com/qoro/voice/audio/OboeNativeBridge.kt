package com.qoro.voice.audio

/**
 * Thin JNI bridge to Oboe C++ real-time 48 kHz mono streams backed by `qoro_core` lock-free rings.
 */
object OboeNativeBridge {
    init {
        System.loadLibrary("qoro_core")
        System.loadLibrary("qoro_oboe")
    }

    external fun nativeStart(
        engineHandle: Long,
        profileId: Int,
        inputDeviceId: Int,
        outputDeviceId: Int,
    ): Boolean

    external fun nativeStop()
}
