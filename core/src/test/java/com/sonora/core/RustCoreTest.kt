package com.sonora.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class RustCoreTest {
    @Test
    fun followedArtistMigrationPayloadPreservesTimestampAndKnownReleases() {
        val followed = com.sonora.data.releases.NewReleases.Followed(
            browseId = "UClegacy", name = "Artist", thumbnailUrl = null,
            known = setOf("z", "a"), followedAt = 42L,
        )
        val payload = RustCore.followedArtistsImportPayload(listOf(followed))
        val json = kotlinx.serialization.json.Json.parseToJsonElement(payload).toString()
        assertEquals("""{"artists":[{"browse_id":"UClegacy","name":"Artist","thumbnail_url":null,"known_release_ids":["a","z"],"followed_at_ms":42}]}""", json)
    }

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
