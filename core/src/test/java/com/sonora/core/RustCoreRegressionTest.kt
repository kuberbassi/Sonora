package com.sonora.core

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Host-JVM JNI bridge integration regression suite verifying shared RustCore
 * playback, queue, repeat/shuffle, config, SponsorBlock, and error contracts.
 * Note: This runs on host JVM against `sonora_core.dll`, NOT on Android hardware.
 */
class RustCoreRegressionTest {
    private fun track(id: String, title: String) = buildJsonObject {
        put("id", id)
        put("title", title)
        put("artist", "Test Artist")
        put("duration_ms", 180_000L)
        put("is_explicit", false)
    }

    @Test
    fun playbackQueueRepeatShuffleAndPreviousWorkOverJni() {
        assertTrue("Expected host-JVM RustCore.available", RustCore.available)
        val playPayload = buildJsonObject {
            put("tracks", JsonArray(listOf(track("t1", "One"), track("t2", "Two"), track("t3", "Three"))))
            put("start_index", 0)
            put("smart_available", false)
        }.toString()
        val started = RustCore.playTracks(playPayload, epoch = 10L)
        assertTrue("Expected Ok, got $started", started is RustCore.ContractResult.Ok)
        assertEquals(10L, (started as RustCore.ContractResult.Ok).epoch)

        assertNotNull(RustCore.enqueueNext(JsonArray(listOf(track("t_next", "Next Up")))))
        assertNotNull(RustCore.enqueueLast(JsonArray(listOf(track("t_last", "Last Up")))))
        assertNotNull(RustCore.moveQueueItem(1, 2))
        assertNotNull(RustCore.removeQueueItem(2))

        val playing = RustCore.setPlaybackStatus("Playing", 12_500L) as? JsonObject
        assertEquals("Playing", playing?.get("status")?.jsonPrimitive?.contentOrNull)
        assertEquals("12500", playing?.get("position_ms")?.jsonPrimitive?.contentOrNull)

        // Repeat cycle returns valid non-null mode transitions.
        val r1 = RustCore.cycleRepeat() as? JsonObject
        assertNotNull(r1?.get("repeat"))
        val r2 = RustCore.cycleRepeat() as? JsonObject
        assertNotNull(r2?.get("repeat"))
        val r3 = RustCore.cycleRepeat() as? JsonObject
        assertNotNull(r3?.get("repeat"))

        // Toggle shuffle on then off.
        assertNotNull(RustCore.toggleShuffle(seed = 12345L))
        assertNotNull(RustCore.toggleShuffle(seed = 12345L))

        // Stepping previous past the restart threshold restarts current track.
        val prevRestart = RustCore.previousTrack(positionMs = 15_000L) as? JsonObject
        assertEquals("true", prevRestart?.get("restarted")?.jsonPrimitive?.contentOrNull)

        // Clear upcoming leaves active track intact.
        assertNotNull(RustCore.clearUpcoming())
        val paused = RustCore.setPlaybackStatus("Paused", 15_000L) as? JsonObject
        assertEquals("Paused", paused?.get("status")?.jsonPrimitive?.contentOrNull)
    }

    @Test
    fun configRoundTripMalformedSponsorBlockAndErrorPropagation() {
        assertTrue(RustCore.available)
        val cfg = RustCore.getConfig() as? JsonObject
        assertNotNull("Expected get_config object", cfg)
        val saved = RustCore.saveConfig(cfg.toString()) as? JsonObject
        assertNotNull("Expected save_config round-trip", saved)

        // Malformed and non-matching SponsorBlock payloads fail safely to empty arrays.
        assertEquals(0, (RustCore.sponsorblockParsePrefix("not-json", "vid1") as? JsonArray)?.size)
        assertEquals(0, (RustCore.sponsorblockParsePrefix("""[{"videoID":"other","segments":[]}]""", "vid1") as? JsonArray)?.size)

        val valid = RustCore.sponsorblockParsePrefix(
            """[{"videoID":"vid1","segments":[{"segment":[10.0,15.5],"category":"sponsor","actionType":"skip","UUID":"u1","videoDuration":120.0},{"segment":[20.0,25.0],"category":"sponsor","actionType":"mute","UUID":"u2"}]}]""",
            "vid1",
        ) as? JsonArray
        assertEquals(1, valid?.size)
        assertEquals("u1", valid?.first()?.jsonObject?.get("uuid")?.jsonPrimitive?.contentOrNull)
        assertEquals("120000", valid?.first()?.jsonObject?.get("video_duration_ms")?.jsonPrimitive?.contentOrNull)

        // Invalid payload yields structured invalid_input error (non-retryable) with echoed epoch.
        val bad = RustCore.dispatchContract("resolve_stream", "{}", epoch = 99L)
        assertTrue("Expected Err, got $bad", bad is RustCore.ContractResult.Err)
        bad as RustCore.ContractResult.Err
        assertEquals(99L, bad.epoch)
        assertEquals(RustCore.CoreErrorCode.invalid_input, bad.error.code)
        assertFalse(bad.error.retryable)
    }
}
