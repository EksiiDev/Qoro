package com.qoro.voice.audio

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.util.Log
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Hardware-backed AndroidKeyStore AES-256-GCM helper for encrypting QORO_SERVER_SECRET at rest.
 * Resilient against OEM KeyStore invalidations: recreates key once and never crashes the UI.
 */
object SecureSecretStore {
    private const val TAG = "QoroSecretStore"
    private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
    private const val KEY_ALIAS = "qoro_server_secret_aes_gcm_v1"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val GCM_IV_LEN = 12
    private const val GCM_TAG_BITS = 128

    fun encrypt(plaintext: String): String? {
        if (plaintext.isEmpty()) return ""
        return try {
            encryptWithKey(plaintext, getOrCreateKey(forceRecreate = false))
        } catch (firstErr: Throwable) {
            Log.w(TAG, "KeyStore encrypt failed; regenerating key alias", firstErr)
            try {
                encryptWithKey(plaintext, getOrCreateKey(forceRecreate = true))
            } catch (secondErr: Throwable) {
                Log.e(TAG, "KeyStore permanently unavailable on this device", secondErr)
                null
            }
        }
    }

    fun decrypt(encoded: String): String {
        if (encoded.isEmpty()) return ""
        return try {
            val combined = Base64.decode(encoded, Base64.DEFAULT)
            if (combined.size <= GCM_IV_LEN) return ""
            val iv = combined.copyOfRange(0, GCM_IV_LEN)
            val ciphertext = combined.copyOfRange(GCM_IV_LEN, combined.size)
            val key = getOrCreateKey(forceRecreate = false)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(GCM_TAG_BITS, iv))
            String(cipher.doFinal(ciphertext), Charsets.UTF_8)
        } catch (_: Throwable) {
            ""
        }
    }

    private fun encryptWithKey(plaintext: String, key: SecretKey): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val iv = cipher.iv
        val ciphertext = cipher.doFinal(plaintext.toByteArray(Charsets.UTF_8))
        val combined = ByteArray(iv.size + ciphertext.size)
        System.arraycopy(iv, 0, combined, 0, iv.size)
        System.arraycopy(ciphertext, 0, combined, iv.size, ciphertext.size)
        return Base64.encodeToString(combined, Base64.NO_WRAP)
    }

    @Synchronized
    private fun getOrCreateKey(forceRecreate: Boolean): SecretKey {
        val ks = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
        if (forceRecreate) {
            runCatching { ks.deleteEntry(KEY_ALIAS) }
        } else {
            val existing = runCatching {
                ks.getEntry(KEY_ALIAS, null) as? KeyStore.SecretKeyEntry
            }.getOrNull()
            if (existing != null) {
                return existing.secretKey
            }
        }
        val keyGen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        keyGen.init(spec)
        return keyGen.generateKey()
    }
}
