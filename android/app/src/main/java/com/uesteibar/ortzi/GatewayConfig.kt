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

enum class ConnectMethod {
    PASSWORD,
    TOKEN,
}

sealed interface GatewayAuth {
    data class Password(val username: String, val password: String) : GatewayAuth {
        override fun toString(): String = "Password(username=***, password=***)"
    }

    data class Token(val token: String) : GatewayAuth {
        override fun toString(): String = "Token(token=***)"
    }
}

data class StoredGateway(
    val address: String,
    val auth: GatewayAuth,
) {
    override fun toString(): String = "StoredGateway(address=$address, auth=$auth)"
}

data class ConnectState(
    val method: ConnectMethod = ConnectMethod.PASSWORD,
    val address: String = "",
    val username: String = "",
    val password: String = "",
    val token: String = "",
    val inProgress: Boolean = false,
    val error: String? = null,
    val progressMessage: String? = null,
) {
    fun withAddress(value: String): ConnectState =
        if (inProgress) this else copy(address = value, error = null)

    fun withUsername(value: String): ConnectState =
        if (inProgress) this else copy(username = value, error = null)

    fun withPassword(value: String): ConnectState =
        if (inProgress) this else copy(password = value, error = null)

    fun withToken(value: String): ConnectState =
        if (inProgress) this else copy(token = value, error = null)

    fun toggleMethod(): ConnectState {
        if (inProgress) return this
        val next = when (method) {
            ConnectMethod.PASSWORD -> ConnectMethod.TOKEN
            ConnectMethod.TOKEN -> ConnectMethod.PASSWORD
        }
        return copy(
            method = next,
            error = null,
            progressMessage = null,
        )
    }

    fun validate(): ValidationResult = when (method) {
        ConnectMethod.PASSWORD -> GatewayValidator.validatePassword(address, username, password)
        ConnectMethod.TOKEN -> GatewayValidator.validateToken(address, token)
    }

    fun withValidationError(message: String): ConnectState = copy(
        inProgress = false,
        progressMessage = null,
        error = message,
    )

    fun connecting(): ConnectState = copy(
        inProgress = true,
        error = null,
        progressMessage = null,
    )

    fun withProgress(message: String?): ConnectState = copy(
        progressMessage = message?.takeIf { it.isNotBlank() },
    )

    fun failed(message: String?): ConnectState = copy(
        password = if (method == ConnectMethod.PASSWORD) "" else password,
        inProgress = false,
        progressMessage = null,
        error = message?.takeIf { it.isNotBlank() } ?: "Could not connect to the gateway",
    )

    fun connected(): ConnectState = copy(
        password = "",
        token = "",
        inProgress = false,
        error = null,
        progressMessage = null,
    )

    fun clearNotices(): ConnectState = copy(
        error = null,
        progressMessage = null,
    )

    fun reset(): ConnectState = ConnectState()

    override fun toString(): String =
        "ConnectState(method=$method, address=$address, username=***, password=***, token=***, " +
            "inProgress=$inProgress, error=$error)"
}

sealed interface ValidationResult {
    data class Valid(val gateway: StoredGateway) : ValidationResult
    data class Invalid(val message: String) : ValidationResult
}

object GatewayValidator {
    fun validatePassword(
        rawAddress: String,
        rawUsername: String,
        rawPassword: String,
    ): ValidationResult {
        val (address, addressError) = validateAddress(rawAddress)
        if (addressError != null || address == null) {
            return ValidationResult.Invalid(addressError ?: "Enter a valid http or https gateway address")
        }
        val username = rawUsername.trim()
        if (username.isEmpty()) {
            return ValidationResult.Invalid("Enter a username")
        }
        if (rawPassword.isEmpty()) {
            return ValidationResult.Invalid("Enter a password")
        }
        return ValidationResult.Valid(
            StoredGateway(
                address = address,
                auth = GatewayAuth.Password(username = username, password = rawPassword),
            ),
        )
    }

    fun validateToken(rawAddress: String, rawToken: String): ValidationResult {
        val (address, addressError) = validateAddress(rawAddress)
        if (addressError != null || address == null) {
            return ValidationResult.Invalid(addressError ?: "Enter a valid http or https gateway address")
        }
        val token = rawToken.trim()
        if (token.isEmpty()) {
            return ValidationResult.Invalid("Enter a session token")
        }
        return ValidationResult.Valid(
            StoredGateway(
                address = address,
                auth = GatewayAuth.Token(token = token),
            ),
        )
    }

    private fun validateAddress(rawAddress: String): Pair<String?, String?> {
        val address = rawAddress.trim()
        if (address.isEmpty()) {
            return null to "Enter a gateway address, for example http://host:9119"
        }
        val uri = try {
            URI(address)
        } catch (_: Exception) {
            return null to "Enter a valid http or https gateway address"
        }
        val scheme = uri.scheme?.lowercase()
        if (scheme != "http" && scheme != "https") {
            return null to "Gateway address must start with http:// or https://"
        }
        val host = uri.host
        if (host.isNullOrBlank()) {
            return null to "Gateway address needs a host, for example http://host:9119"
        }
        if (uri.port < -1 || uri.port > 65535) {
            return null to "Gateway port is out of range"
        }
        return address to null
    }
}

interface CredentialsStore {
    /** Whether a sign-in is stored, told without the key store and so at once. */
    fun hasStored(): Boolean

    /** Reads it with the key store, which is slow to answer. */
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
    private const val MAGIC_V2 = -2
    private const val KIND_TOKEN: Byte = 1
    private const val KIND_PASSWORD: Byte = 2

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
        return when (val auth = gateway.auth) {
            is GatewayAuth.Token -> {
                val tokenBytes = auth.token.toByteArray(StandardCharsets.UTF_8)
                val out = ByteArray(4 + 1 + 4 + addrBytes.size + 4 + tokenBytes.size)
                val buf = ByteBuffer.wrap(out)
                buf.putInt(MAGIC_V2)
                buf.put(KIND_TOKEN)
                putStringBytes(buf, addrBytes)
                putStringBytes(buf, tokenBytes)
                out
            }

            is GatewayAuth.Password -> {
                val userBytes = auth.username.toByteArray(StandardCharsets.UTF_8)
                val passBytes = auth.password.toByteArray(StandardCharsets.UTF_8)
                val out = ByteArray(4 + 1 + 4 + addrBytes.size + 4 + userBytes.size + 4 + passBytes.size)
                val buf = ByteBuffer.wrap(out)
                buf.putInt(MAGIC_V2)
                buf.put(KIND_PASSWORD)
                putStringBytes(buf, addrBytes)
                putStringBytes(buf, userBytes)
                putStringBytes(buf, passBytes)
                out
            }
        }
    }

    fun decodePayload(bytes: ByteArray): StoredGateway? {
        return try {
            if (bytes.size < 8) return null
            val buf = ByteBuffer.wrap(bytes)
            val first = buf.int
            if (first == MAGIC_V2) {
                if (!buf.hasRemaining()) return null
                when (buf.get()) {
                    KIND_TOKEN -> {
                        val address = readString(buf)?.trim() ?: return null
                        val token = readString(buf)?.trim() ?: return null
                        if (buf.hasRemaining() || address.isEmpty() || token.isEmpty()) {
                            null
                        } else {
                            StoredGateway(address, GatewayAuth.Token(token))
                        }
                    }

                    KIND_PASSWORD -> {
                        val address = readString(buf)?.trim() ?: return null
                        val username = readString(buf)?.trim() ?: return null
                        val password = readString(buf) ?: return null
                        if (buf.hasRemaining() || address.isEmpty() || username.isEmpty() || password.isEmpty()) {
                            null
                        } else {
                            StoredGateway(address, GatewayAuth.Password(username, password))
                        }
                    }

                    else -> null
                }
            } else {
                // Legacy v1 token payload: [addrLen][addr][tokenLen][token]
                if (first <= 0 || first > buf.remaining() - 4) return null
                val addrBytes = ByteArray(first)
                buf.get(addrBytes)
                val token = readString(buf)?.trim() ?: return null
                val address = String(addrBytes, StandardCharsets.UTF_8).trim()
                if (buf.hasRemaining() || address.isEmpty() || token.isEmpty()) {
                    null
                } else {
                    StoredGateway(address, GatewayAuth.Token(token))
                }
            }
        } catch (_: Exception) {
            null
        }
    }

    private fun putStringBytes(buf: ByteBuffer, bytes: ByteArray) {
        buf.putInt(bytes.size)
        buf.put(bytes)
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
 * Stores the gateway address and credentials (username + password or session token) encrypted with
 * an AES-256-GCM key held in the Android Keystore. The backing SharedPreferences file is excluded
 * from Auto Backup and device transfer.
 */
class KeystoreCredentialsStore(context: Context) : CredentialsStore {
    private val prefs: SharedPreferences =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun hasStored(): Boolean = prefs.contains(KEY_BLOB)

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
