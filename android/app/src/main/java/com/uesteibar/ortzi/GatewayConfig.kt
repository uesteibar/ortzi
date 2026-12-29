package com.uesteibar.ortzi

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.net.URI
import java.nio.ByteBuffer
import java.nio.charset.StandardCharsets
import java.security.KeyStore
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

data class StoredGateway(
    val address: String,
    val token: String,
) {
    override fun toString(): String = "StoredGateway(address=$address, token=***)"
}

sealed interface ValidationResult {
    data class Valid(val gateway: StoredGateway) : ValidationResult
    data class Invalid(val message: String) : ValidationResult
}

object GatewayValidator {
    fun validate(rawAddress: String, rawToken: String): ValidationResult {
        val address = rawAddress.trim()
        val token = rawToken.trim()

        if (address.isEmpty()) {
            return ValidationResult.Invalid("Enter a gateway address, for example http://host:9119")
        }
        val uri = try {
            URI(address)
        } catch (_: Exception) {
            return ValidationResult.Invalid("Enter a valid http or https gateway address")
        }
        val scheme = uri.scheme?.lowercase()
        if (scheme != "http" && scheme != "https") {
            return ValidationResult.Invalid("Gateway address must start with http:// or https://")
        }
        val host = uri.host
        if (host.isNullOrBlank()) {
            return ValidationResult.Invalid("Gateway address needs a host, for example http://host:9119")
        }
        if (uri.port < -1 || uri.port > 65535) {
            return ValidationResult.Invalid("Gateway port is out of range")
        }
        if (token.isEmpty()) {
            return ValidationResult.Invalid("Enter a session token")
        }
        return ValidationResult.Valid(StoredGateway(address = address, token = token))
    }
}

interface CredentialsStore {
    fun load(): StoredGateway?
    fun save(gateway: StoredGateway)
    fun clear()
}

/**
 * Pure AES-GCM encoding/decoding helper so crypto round-trip and tamper handling can be unit-tested
 * on the JVM as well as used with an AndroidKeyStore key on device.
 */
internal object GatewayCrypto {
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val GCM_TAG_BITS = 128
    private const val DELIMITER = "."

    fun encrypt(plaintext: ByteArray, key: SecretKey): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val iv = cipher.iv
        val ciphertext = cipher.doFinal(plaintext)
        val encoder = Base64.getEncoder().withoutPadding()
        return encoder.encodeToString(iv) + DELIMITER + encoder.encodeToString(ciphertext)
    }

    fun decrypt(encoded: String, key: SecretKey): ByteArray? {
        val parts = encoded.split(DELIMITER)
        if (parts.size != 2) return null
        return try {
            val decoder = Base64.getDecoder()
            val iv = decoder.decode(parts[0])
            val ciphertext = decoder.decode(parts[1])
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(GCM_TAG_BITS, iv))
            cipher.doFinal(ciphertext)
        } catch (_: Exception) {
            null
        }
    }

    fun encodePayload(gateway: StoredGateway): ByteArray {
        val addrBytes = gateway.address.toByteArray(StandardCharsets.UTF_8)
        val tokenBytes = gateway.token.toByteArray(StandardCharsets.UTF_8)
        val out = ByteArray(8 + addrBytes.size + tokenBytes.size)
        val buf = ByteBuffer.wrap(out)
        buf.putInt(addrBytes.size)
        buf.put(addrBytes)
        buf.putInt(tokenBytes.size)
        buf.put(tokenBytes)
        return out
    }

    fun decodePayload(bytes: ByteArray): StoredGateway? {
        return try {
            if (bytes.size < 8) return null
            val buf = ByteBuffer.wrap(bytes)
            val addrLen = buf.int
            if (addrLen <= 0 || addrLen > buf.remaining() - 4) return null
            val addrBytes = ByteArray(addrLen)
            buf.get(addrBytes)
            val tokenLen = buf.int
            if (tokenLen <= 0 || tokenLen != buf.remaining()) return null
            val tokenBytes = ByteArray(tokenLen)
            buf.get(tokenBytes)
            val address = String(addrBytes, StandardCharsets.UTF_8).trim()
            val token = String(tokenBytes, StandardCharsets.UTF_8).trim()
            if (address.isEmpty() || token.isEmpty()) null else StoredGateway(address, token)
        } catch (_: Exception) {
            null
        }
    }
}

/**
 * Stores the gateway address and session token encrypted with an AES-256-GCM key held in the
 * Android Keystore. The backing SharedPreferences file is excluded from Auto Backup.
 */
class KeystoreCredentialsStore(context: Context) : CredentialsStore {
    private val prefs: SharedPreferences =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun load(): StoredGateway? {
        val blob = prefs.getString(KEY_BLOB, null) ?: return null
        val key = existingKey() ?: run {
            clear()
            return null
        }
        val plaintext = GatewayCrypto.decrypt(blob, key) ?: run {
            clear()
            return null
        }
        val decoded = GatewayCrypto.decodePayload(plaintext)
        plaintext.fill(0)
        if (decoded == null) {
            clear()
        }
        return decoded
    }

    override fun save(gateway: StoredGateway) {
        val key = getOrCreateKey()
        val plaintext = GatewayCrypto.encodePayload(gateway)
        val blob = try {
            GatewayCrypto.encrypt(plaintext, key)
        } finally {
            plaintext.fill(0)
        }
        prefs.edit().putString(KEY_BLOB, blob).apply()
    }

    override fun clear() {
        prefs.edit().remove(KEY_BLOB).apply()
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
        const val PREFS_NAME = "ortzi_gateway_secret"
        private const val KEY_BLOB = "blob"
        private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
        private const val KEY_ALIAS = "ortzi_gateway_credentials_v1"
    }
}
