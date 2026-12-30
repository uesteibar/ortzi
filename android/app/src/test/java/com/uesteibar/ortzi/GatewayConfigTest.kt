package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.charset.StandardCharsets
import java.util.Base64
import javax.crypto.KeyGenerator

class GatewayConfigTest {

    @Test
    fun validatorAcceptsHttpAndHttpsAddressesWithToken() {
        val http = GatewayValidator.validateToken("  http://10.0.2.2:9119  ", "  tok-123  ")
        assertEquals(
            ValidationResult.Valid(
                StoredGateway("http://10.0.2.2:9119", GatewayAuth.Token("tok-123")),
            ),
            http,
        )

        val https = GatewayValidator.validateToken("https://gateway.example/hermes", "tok-abc")
        assertEquals(
            ValidationResult.Valid(
                StoredGateway("https://gateway.example/hermes", GatewayAuth.Token("tok-abc")),
            ),
            https,
        )
    }

    @Test
    fun validatorAcceptsPasswordAndPreservesPasswordWhitespace() {
        val valid = GatewayValidator.validatePassword(
            "  https://gateway.example/hermes  ",
            "  owner  ",
            " pass with spaces ",
        )
        assertEquals(
            ValidationResult.Valid(
                StoredGateway(
                    address = "https://gateway.example/hermes",
                    auth = GatewayAuth.Password(
                        username = "owner",
                        password = " pass with spaces ",
                    ),
                ),
            ),
            valid,
        )
    }

    @Test
    fun validatorRejectsBadAddressesAndBlankCredentials() {
        assertTrue(GatewayValidator.validateToken("", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validateToken("ftp://host:9119", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validateToken("host:9119", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validateToken("http://", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validateToken("http://has space:9119", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validateToken("http://host:9119", "   ") is ValidationResult.Invalid)

        assertTrue(GatewayValidator.validatePassword("", "owner", "pass") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validatePassword("http://host:9119", "   ", "pass") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validatePassword("http://host:9119", "owner", "") is ValidationResult.Invalid)
    }

    @Test
    fun storedGatewayAndConnectStateToStringNeverExposeSecrets() {
        val tokenGw = StoredGateway("http://host:9119", GatewayAuth.Token("super-secret-token"))
        assertFalse(tokenGw.toString().contains("super-secret-token"))

        val passGw = StoredGateway(
            "http://host:9119",
            GatewayAuth.Password("secret-user", "super-secret-pass"),
        )
        assertFalse(passGw.toString().contains("secret-user"))
        assertFalse(passGw.toString().contains("super-secret-pass"))

        val state = ConnectState(
            address = "http://host:9119",
            username = "secret-user",
            password = "super-secret-pass",
            token = "super-secret-token",
        )
        assertFalse(state.toString().contains("secret-user"))
        assertFalse(state.toString().contains("super-secret-pass"))
        assertFalse(state.toString().contains("super-secret-token"))
    }

    @Test
    fun cryptoRoundTripsPasswordTokenAndLegacyV1AndDetectsTampering() {
        val keyGen = KeyGenerator.getInstance("AES")
        keyGen.init(256)
        val key = keyGen.generateKey()

        val passwordGw = StoredGateway(
            "http://10.0.2.2:9119",
            GatewayAuth.Password("owner", "secret-pass "),
        )
        val passPayload = GatewayCrypto.encodePayload(passwordGw)
        val encryptedPass = GatewayCrypto.encrypt(passPayload, key)

        assertFalse(encryptedPass.contains("owner"))
        assertFalse(encryptedPass.contains("secret-pass"))
        assertFalse(encryptedPass.contains("10.0.2.2"))

        val decryptedPass = GatewayCrypto.decrypt(encryptedPass, key)
        assertEquals(passwordGw, GatewayCrypto.decodePayload(decryptedPass!!))

        // Different encryption uses a fresh IV
        val encryptedPass2 = GatewayCrypto.encrypt(passPayload, key)
        assertNotEquals(encryptedPass, encryptedPass2)

        // Tampering with ciphertext fails authentication
        // A byte of the data changes, not a Base64 character: the last one can carry unused bits.
        val (iv, data) = encryptedPass.split('.')
        val bytes = Base64.getDecoder().decode(data)
        bytes[bytes.lastIndex] = (bytes.last().toInt() xor 1).toByte()
        val tampered = iv + "." + Base64.getEncoder().withoutPadding().encodeToString(bytes)
        assertNull(GatewayCrypto.decrypt(tampered, key))

        // Token payload round-trip
        val tokenGw = StoredGateway("http://10.0.2.2:9119", GatewayAuth.Token("secret-token-value"))
        val encryptedToken = GatewayCrypto.encrypt(GatewayCrypto.encodePayload(tokenGw), key)
        assertEquals(tokenGw, GatewayCrypto.decodePayload(GatewayCrypto.decrypt(encryptedToken, key)!!))

        // Legacy v1 binary format decodes to Token
        val addrBytes = "http://10.0.2.2:9119".toByteArray(StandardCharsets.UTF_8)
        val tokBytes = "legacy-tok".toByteArray(StandardCharsets.UTF_8)
        val legacy = ByteArray(8 + addrBytes.size + tokBytes.size)
        ByteBuffer.wrap(legacy)
            .putInt(addrBytes.size)
            .put(addrBytes)
            .putInt(tokBytes.size)
            .put(tokBytes)
        assertEquals(
            StoredGateway("http://10.0.2.2:9119", GatewayAuth.Token("legacy-tok")),
            GatewayCrypto.decodePayload(legacy),
        )
    }

    @Test
    fun connectStateDefaultsToPasswordAndSwapsToTokenAndBack() {
        val initial = ConnectState()
        assertEquals(ConnectMethod.PASSWORD, initial.method)
        assertFalse(initial.inProgress)
        assertNull(initial.error)

        val edited = initial
            .withAddress("http://host:9119")
            .withUsername("owner")
            .withPassword("pass")
            .withValidationError("Enter a password")
        assertEquals("Enter a password", edited.error)

        // Swapping to token preserves address and clears the error
        val asToken = edited.toggleMethod()
        assertEquals(ConnectMethod.TOKEN, asToken.method)
        assertEquals("http://host:9119", asToken.address)
        assertNull(asToken.error)

        // Swapping back restores password mode
        val backToPassword = asToken.withToken("tok-1").toggleMethod()
        assertEquals(ConnectMethod.PASSWORD, backToPassword.method)
        assertEquals("http://host:9119", backToPassword.address)
        assertEquals("owner", backToPassword.username)

        // Edits and swaps are ignored while connecting
        val busy = backToPassword.connecting()
        assertTrue(busy.inProgress)
        assertEquals(busy, busy.withAddress("http://other:9119"))
        assertEquals(busy, busy.withUsername("other"))
        assertEquals(busy, busy.withPassword("other"))
        assertEquals(busy, busy.withToken("other"))
        assertEquals(busy, busy.toggleMethod())
    }

    @Test
    fun connectStateRefusedPasswordSignInKeepsFieldsAndEmptiesPassword() {
        val refusedMsg = "The gateway refused the username or the password"
        val afterFailure = ConnectState()
            .withAddress("https://gateway.example")
            .withUsername("owner")
            .withPassword("wrong-pass")
            .connecting()
            .withProgress("Signing in")
            .failed(refusedMsg)

        assertFalse(afterFailure.inProgress)
        assertNull(afterFailure.progressMessage)
        assertEquals(refusedMsg, afterFailure.error)
        assertEquals(ConnectMethod.PASSWORD, afterFailure.method)
        assertEquals("https://gateway.example", afterFailure.address)
        assertEquals("owner", afterFailure.username)
        assertEquals("", afterFailure.password)

        // Typing a new password clears the refusal message
        val retrying = afterFailure.withPassword("right-pass")
        assertNull(retrying.error)
        assertEquals("right-pass", retrying.password)
    }

    @Test
    fun connectStateRefusedTokenKeepsFieldsAndResetClearsEverything() {
        val failedToken = ConnectState()
            .toggleMethod()
            .withAddress("http://host:9119")
            .withToken("bad-token")
            .connecting()
            .failed("The gateway refused the token")

        assertFalse(failedToken.inProgress)
        assertEquals(ConnectMethod.TOKEN, failedToken.method)
        assertEquals("http://host:9119", failedToken.address)
        assertEquals("bad-token", failedToken.token)
        assertEquals("The gateway refused the token", failedToken.error)

        val connected = failedToken.connecting().connected()
        assertFalse(connected.inProgress)
        assertEquals("", connected.password)
        assertEquals("", connected.token)
        assertNull(connected.error)

        val disconnected = failedToken.reset()
        assertEquals(ConnectState(), disconnected)
        assertEquals(ConnectMethod.PASSWORD, disconnected.method)
    }
}
