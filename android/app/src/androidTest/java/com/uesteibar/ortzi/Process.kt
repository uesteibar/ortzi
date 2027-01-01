package com.uesteibar.ortzi

import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext

/** Nothing to do: the phone does it, and each test has its own app process. */
fun startAsOnAPhone() = Unit

/** The phone runs the app by itself while a test waits. */
fun appTime(): CoroutineContext = EmptyCoroutineContext
