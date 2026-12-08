package com.qoro.voice.audio

import android.util.Log

/**
 * Thin JNI bridge to Oboe C++ real-time 48 kHz mono streams backed by `qoro_core` lock-free rings.
 * Loads native libraries lazily and safely so link failures surface as clean UI errors instead of crashes.
 */
object OboeNativeBridge {
    private const val TAG = "QoroOboeBridge"

    @Volatile
    private var loadAttempted = false

    @Volatile
    private var loaded = false

    @Volatile
    var lastLoadError: String? = null
        private set

    @Synchronized
    private fun ensureLoaded(): Boolean {
        if (loadAttempted) return loaded
        loadAttempted = true
        return try {
            System.loadLibrary("qoro_core")
            System.loadLibrary("qoro_oboe")
            loaded = true
            lastLoadError = null
            true
        } catch (t: Throwable) {
            Log.e(TAG, "Failed to load native audio libraries", t)
            loaded = false
            lastLoadError = t.message ?: t::class.java.simpleName
            false
        }
    }

    fun safeStart(
        engineHandle: Long,
        profileId: Int,
        inputDeviceId: Int,
        outputDeviceId: Int,
    ): Boolean {
        if (!ensureLoaded()) return false
        return try {
            nativeStart(engineHandle, profileId, inputDeviceId, outputDeviceId)
        } catch (t: Throwable) {
            Log.e(TAG, "nativeStart failed", t)
            false
        }
    }

    fun safeStop() {
        if (!loaded) return
        try {
            nativeStop()
        } catch (t: Throwable) {
            Log.e(TAG, "nativeStop failed", t)
        }
    }

    private external fun nativeStart(
        engineHandle: Long,
        profileId: Int,
        inputDeviceId: Int,
        outputDeviceId: Int,
    ): Boolean

    private external fun nativeStop()
}
