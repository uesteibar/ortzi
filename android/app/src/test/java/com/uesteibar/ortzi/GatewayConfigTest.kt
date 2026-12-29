package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import javax.crypto.KeyGenerator

class GatewayConfigTest {

    @Test
    fun validatorAcceptsHttpAndHttpsAddressesWithToken() {
        val http = GatewayValidator.validate("  http://10.0.2.2:9119  ", "  tok-123  ")
        assertEquals(
            ValidationResult.Valid(StoredGateway("http://10.0.2.2:9119", "tok-123")),
            http,
        )

        val https = GatewayValidator.validate("https://gateway.example/hermes", "tok-abc")
        assertEquals(
            ValidationResult.Valid(StoredGateway("https://gateway.example/hermes", "tok-abc")),
            https,
        )
    }

    @Test
    fun validatorRejectsBadAddressesAndBlankToken() {
        assertTrue(GatewayValidator.validate("", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validate("ftp://host:9119", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validate("host:9119", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validate("http://", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validate("http://has space:9119", "tok") is ValidationResult.Invalid)
        assertTrue(GatewayValidator.validate("http://host:9119", "   ") is ValidationResult.Invalid)
    }

    @Test
    fun storedGatewayToStringNeverExposesToken() {
        val gw = StoredGateway("http://host:9119", "super-secret-value")
        assertFalse(gw.toString().contains("super-secret-value"))
    }

    @Test
    fun cryptoRoundTripsAndDetectsTampering() {
        val keyGen = KeyGenerator.getInstance("AES")
        keyGen.init(256)
        val key = keyGen.generateKey()

        val original = StoredGateway("http://10.0.2.2:9119", "secret-token-value")
        val payload = GatewayCrypto.encodePayload(original)
        val encrypted = GatewayCrypto.encrypt(payload, key)

        assertFalse(encrypted.contains("secret-token-value"))
        assertFalse(encrypted.contains("10.0.2.2"))

        val decrypted = GatewayCrypto.decrypt(encrypted, key)
        assertEquals(original, GatewayCrypto.decodePayload(decrypted!!))

        // Different encryption uses a fresh IV
        val encrypted2 = GatewayCrypto.encrypt(payload, key)
        assertNotEquals(encrypted, encrypted2)

        // Tampering with ciphertext fails authentication
        val lastChar = if (encrypted.last() == 'A') 'B' else 'A'
        val tampered = encrypted.dropLast(1) + lastChar
        assertNull(GatewayCrypto.decrypt(tampered, key))
    }
}
