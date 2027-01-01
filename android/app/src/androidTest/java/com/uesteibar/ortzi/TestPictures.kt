package com.uesteibar.ortzi

import androidx.test.platform.app.InstrumentationRegistry

/** A picture of src/androidTest/assets/pictures. */
fun testPicture(name: String): ByteArray =
    InstrumentationRegistry.getInstrumentation().context.assets.open("pictures/$name").use { it.readBytes() }
