package com.uesteibar.ortzi

/** A picture of src/androidTest/assets/pictures, which the unit tests have as a resource. */
fun testPicture(name: String): ByteArray =
    checkNotNull(Thread.currentThread().contextClassLoader!!.getResourceAsStream("pictures/$name")) { "no $name" }
        .use { it.readBytes() }
