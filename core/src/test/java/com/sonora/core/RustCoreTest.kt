package com.sonora.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class RustCoreTest {
    @Test
    fun gracefullyFallsBackWhenNativeLibsAreAbsentOnJvm() {
        assertFalse(RustCore.loaded)
        assertFalse(RustCore.available)
        assertNull(RustCore.version())
        assertNull(RustCore.snapshotJson())
        assertNull(RustCore.evaluateQueuePreload(unmetered = true, boost = false))
        assertNull(RustCore.searchAutoEqEntries("sony", 10))
        assertNull(RustCore.loadAutoEqProfile("Sony", "oratory1990", "./test"))

        val payload = RustCore.TrackPayload(
            id = "dQw4w9WgXcQ",
            title = "Sample \"Quoted\" Track",
            artist = "Artist",
            duration_ms = 212_000L,
        )
        assertEquals("dQw4w9WgXcQ", payload.id)
    }
}
