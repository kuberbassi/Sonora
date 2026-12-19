package com.sonora.core

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import org.junit.Assert.*
import org.junit.Test

class NativeHandleGateTest {
    @Test fun concurrentCallsCanUseTheSameLiveHandle() {
        val gate = NativeHandleGate()
        assertEquals(42L, gate.open { 42L })
        assertEquals(42L, gate.open { 99L })
        val entered = CountDownLatch(2)
        val release = CountDownLatch(1)
        val workers = List(2) { thread { gate.use { entered.countDown(); release.await(5, TimeUnit.SECONDS) } } }
        try {
            assertTrue(entered.await(5, TimeUnit.SECONDS))
        } finally {
            release.countDown()
            workers.forEach { it.join(5000) }
            gate.close { }
        }
    }

    @Test fun closingWaitsForActiveCallsAndPreventsLaterUse() {
        val gate = NativeHandleGate()
        gate.open { 42L }
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        val closed = CountDownLatch(1)
        val call = thread { gate.use { entered.countDown(); release.await(5, TimeUnit.SECONDS) } }
        assertTrue(entered.await(5, TimeUnit.SECONDS))
        var freed = 0L
        val closer = thread { gate.close { freed = it }; closed.countDown() }
        try {
            assertFalse(closed.await(100, TimeUnit.MILLISECONDS))
            release.countDown()
            assertTrue(closed.await(5, TimeUnit.SECONDS))
            assertEquals(42L, freed)
            assertNull(gate.use { it })
        } finally {
            release.countDown()
            call.join(5000)
            closer.join(5000)
        }
    }
}
