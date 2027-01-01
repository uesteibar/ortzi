package com.uesteibar.ortzi

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.nio.ByteBuffer
import java.nio.charset.StandardCharsets
import java.security.KeyStore
import java.util.UUID
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import uniffi.ortzi_core.generatePushKeys

/**
 * Per-device Web Push identity: a UUID device id, a P-256 key pair, and a 16-byte auth secret.
 * Never logged, never backed up.
 */
data class PushIdentity(
    val deviceId: String,
    val privateKey: String,
    val p256dh: String,
    val auth: String,
) {
    override fun toString(): String =
        "PushIdentity(deviceId=$deviceId, p256dh=${p256dh.take(8)}…, privateKey=***, auth=***)"
}

interface PushKeyStore {
    fun load(): PushIdentity?
    fun getOrCreate(): PushIdentity
    fun loadFcmToken(): String?
    fun saveFcmToken(token: String)
}

internal object PushIdentityCodec {
    private const val MAGIC = 0x50555348 // "PUSH"

    fun encode(identity: PushIdentity): ByteArray {
        val parts = listOf(
            identity.deviceId.toByteArray(StandardCharsets.UTF_8),
            identity.privateKey.toByteArray(StandardCharsets.UTF_8),
            identity.p256dh.toByteArray(StandardCharsets.UTF_8),
            identity.auth.toByteArray(StandardCharsets.UTF_8),
        )
        val total = 4 + parts.sumOf { 4 + it.size }
        val out = ByteArray(total)
        val buf = ByteBuffer.wrap(out)
        buf.putInt(MAGIC)
        for (part in parts) {
            buf.putInt(part.size)
            buf.put(part)
        }
        return out
    }

    fun decode(bytes: ByteArray): PushIdentity? {
        return try {
            if (bytes.size < 20) return null
            val buf = ByteBuffer.wrap(bytes)
            if (buf.int != MAGIC) return null
            val deviceId = readString(buf) ?: return null
            val privateKey = readString(buf) ?: return null
            val p256dh = readString(buf) ?: return null
            val auth = readString(buf) ?: return null
            if (buf.hasRemaining()) return null
            PushIdentity(deviceId = deviceId, privateKey = privateKey, p256dh = p256dh, auth = auth)
        } catch (_: Exception) {
            null
        }
    }

    private fun readString(buf: ByteBuffer): String? {
        if (buf.remaining() < 4) return null
        val len = buf.int
        if (len <= 0 || len > buf.remaining()) return null
        val raw = ByteArray(len)
        buf.get(raw)
        return String(raw, StandardCharsets.UTF_8)
    }
}

/**
 * Keeps [PushIdentity] and the latest FCM token in app-private storage (`ortzi_push_secret`,
 * excluded from Auto Backup and device transfer), encrypted with an AES-256-GCM key in the
 * Android Keystore.
 */
class KeystorePushKeyStore(context: Context) : PushKeyStore {
    private val prefs: SharedPreferences =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    @Synchronized
    override fun load(): PushIdentity? {
        val blob = prefs.getString(KEY_IDENTITY, null) ?: return null
        val key = existingKey() ?: return null
        val plaintext = GatewayCrypto.decrypt(blob, key) ?: return null
        val decoded = PushIdentityCodec.decode(plaintext)
        plaintext.fill(0)
        return decoded
    }

    @Synchronized
    override fun getOrCreate(): PushIdentity {
        load()?.let { return it }
        val keys = generatePushKeys()
        val created = PushIdentity(
            deviceId = UUID.randomUUID().toString(),
            privateKey = keys.privateKey,
            p256dh = keys.p256dh,
            auth = keys.auth,
        )
        save(created)
        return created
    }

    @Synchronized
    override fun loadFcmToken(): String? {
        val blob = prefs.getString(KEY_FCM_TOKEN, null) ?: return null
        val key = existingKey() ?: return null
        val plaintext = GatewayCrypto.decrypt(blob, key) ?: return null
        val token = String(plaintext, StandardCharsets.UTF_8).trim()
        plaintext.fill(0)
        return token.takeIf { it.isNotEmpty() }
    }

    @Synchronized
    override fun saveFcmToken(token: String) {
        val trimmed = token.trim()
        if (trimmed.isEmpty()) return
        val key = getOrCreateKey()
        val bytes = trimmed.toByteArray(StandardCharsets.UTF_8)
        val blob = try {
            GatewayCrypto.encrypt(bytes, key)
        } finally {
            bytes.fill(0)
        }
        prefs.edit().putString(KEY_FCM_TOKEN, blob).apply()
    }

    private fun save(identity: PushIdentity) {
        val key = getOrCreateKey()
        val plaintext = PushIdentityCodec.encode(identity)
        val blob = try {
            GatewayCrypto.encrypt(plaintext, key)
        } finally {
            plaintext.fill(0)
        }
        prefs.edit().putString(KEY_IDENTITY, blob).apply()
    }

    private fun existingKey(): SecretKey? {
        return try {
            val ks = KeyStore.getInstance(KEYSTORE_PROVIDER)
            ks.load(null)
            ks.getKey(KEY_ALIAS, null) as? SecretKey
        } catch (_: Exception) {
            null
        }
    }

    private fun getOrCreateKey(): SecretKey {
        existingKey()?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        generator.init(spec)
        return generator.generateKey()
    }

    companion object {
        const val PREFS_NAME = "ortzi_push_secret"
        private const val KEY_IDENTITY = "identity"
        private const val KEY_FCM_TOKEN = "fcm_token"
        private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
        private const val KEY_ALIAS = "ortzi_push_keys_v1"
    }
}

/**
 * In-memory store for JVM unit/Robolectric tests where AndroidKeyStore is unavailable.
 */
class InMemoryPushKeyStore(
    initial: PushIdentity? = null,
    initialToken: String? = null,
) : PushKeyStore {
    private var identity: PushIdentity? = initial
    private var token: String? = initialToken

    @Synchronized
    override fun load(): PushIdentity? = identity

    @Synchronized
    override fun getOrCreate(): PushIdentity {
        identity?.let { return it }
        val keys = generatePushKeys()
        return PushIdentity(
            deviceId = UUID.randomUUID().toString(),
            privateKey = keys.privateKey,
            p256dh = keys.p256dh,
            auth = keys.auth,
        ).also { identity = it }
    }

    @Synchronized
    override fun loadFcmToken(): String? = token

    @Synchronized
    override fun saveFcmToken(token: String) {
        this.token = token.trim().takeIf { it.isNotEmpty() }
    }
}
