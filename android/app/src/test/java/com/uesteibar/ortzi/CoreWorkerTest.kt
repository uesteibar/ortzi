package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

class CoreWorkerTest {

    @Test
    fun slowCallDoesNotBlockCallerAndSecondCallWaitsInStrictOrder() {
        val worker = CoreCommandWorker("test-core-worker")
        try {
            val callerThreadName = Thread.currentThread().name
            val firstStarted = CountDownLatch(1)
            val releaseFirst = CountDownLatch(1)
            val bothFinished = CountDownLatch(2)
            val secondStartedWhileFirstBlocked = AtomicBoolean(false)
            val events = Collections.synchronizedList(mutableListOf<String>())
            val workerThreadNames = Collections.synchronizedSet(mutableSetOf<String>())

            val startNs = System.nanoTime()
            worker.enqueue {
                workerThreadNames.add(Thread.currentThread().name)
                events.add("send-1:start")
                firstStarted.countDown()
                releaseFirst.await(5, TimeUnit.SECONDS)
                events.add("send-1:end")
                bothFinished.countDown()
            }
            worker.enqueue {
                workerThreadNames.add(Thread.currentThread().name)
                if (releaseFirst.count > 0) {
                    secondStartedWhileFirstBlocked.set(true)
                }
                events.add("send-2:start")
                events.add("send-2:end")
                bothFinished.countDown()
            }
            val enqueueElapsedMs = (System.nanoTime() - startNs) / 1_000_000L

            assertTrue("Expected slow call not to block caller (took ${enqueueElapsedMs}ms)", enqueueElapsedMs < 200L)
            assertTrue("First call should start on worker", firstStarted.await(5, TimeUnit.SECONDS))
            assertFalse("Second call must not overtake first call", secondStartedWhileFirstBlocked.get())

            releaseFirst.countDown()
            assertTrue("Both calls should finish", bothFinished.await(5, TimeUnit.SECONDS))
            assertEquals(
                listOf("send-1:start", "send-1:end", "send-2:start", "send-2:end"),
                events,
            )
            assertEquals(setOf("test-core-worker"), workerThreadNames)
            assertNotEquals(callerThreadName, workerThreadNames.single())
        } finally {
            worker.shutdown()
        }
    }

    @Test
    fun manyCallsKeepStrictFifoOrderAndSurviveTaskException() {
        val worker = CoreCommandWorker("test-fifo-worker")
        try {
            val received = Collections.synchronizedList(mutableListOf<Int>())
            val done = CountDownLatch(20)

            for (i in 1..20) {
                worker.enqueue {
                    try {
                        if (i == 5) {
                            received.add(i)
                            throw IllegalStateException("boom")
                        }
                        received.add(i)
                    } finally {
                        done.countDown()
                    }
                }
            }

            assertTrue("All 20 tasks should run", done.await(5, TimeUnit.SECONDS))
            assertEquals((1..20).toList(), received)
        } finally {
            worker.shutdown()
        }
    }
}
