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
    fun loadsSharedRustCoreOnHostJvmAndDispatchesCleanly() {
        org.junit.Assert.assertTrue("Expected RustCore.loaded on host JVM", RustCore.loaded)
        org.junit.Assert.assertTrue("Expected RustCore.available on host JVM", RustCore.available)
        assertEquals(com.sonora.core.BuildConfig.VERSION_NAME, RustCore.version())
        org.junit.Assert.assertNotNull(RustCore.snapshotJson())
        org.junit.Assert.assertNotNull(RustCore.evaluateQueuePreload(unmetered = true, boost = false))

        val payload = RustCore.TrackPayload(
            id = "dQw4w9WgXcQ",
            title = "Sample \"Quoted\" Track",
            artist = "Artist",
            duration_ms = 212_000L,
        )
        assertEquals("dQw4w9WgXcQ", payload.id)
    }
}
