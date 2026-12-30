package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.ortzi_core.Effort
import uniffi.ortzi_core.ModelPrefs

class ModelPrefsTest {
    private fun stored(prefs: ModelPrefs) = ModelPrefsPolicy.decode(ModelPrefsPolicy.encode(prefs))

    @Test
    fun whatIsStoredComesBackWhole() {
        val prefs = ModelPrefs(
            kept = listOf("maker/large", "custom:second/family/small"),
            efforts = mapOf("maker/large" to Effort.HIGH, "custom:second/family/small" to Effort.LOW),
        )

        assertEquals(prefs, stored(prefs))
    }

    @Test
    fun aListThatHeNeverEditedIsNotAnEmptyOne() {
        val untouched = ModelPrefs(kept = null, efforts = mapOf("maker/large" to Effort.LOW))
        val emptied = ModelPrefs(kept = emptyList(), efforts = emptyMap())

        assertEquals(untouched, stored(untouched))
        assertEquals(emptied, stored(emptied))
    }

    @Test
    fun nothingStoredIsNoValue() {
        assertNull(ModelPrefsPolicy.decode(null))
    }
}
