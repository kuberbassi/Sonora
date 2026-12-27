package com.sonora.data.sponsorblock

import com.sonora.core.BuildConfig
import com.sonora.data.DebugLog as Log
import com.sonora.data.Http
import java.security.MessageDigest
import java.util.Collections
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.Request

/**
 * SponsorBlock (sponsor.ajay.app): segments of YouTube videos that viewers
 * have marked, most usefully "music_offtopic", the talking, skits and
 * intros in a music video that aren't the song.
 *
 * Lookups go by the first four characters of the video id's SHA-256, so the
 * server never learns which video is playing; the matching one is picked
 * out of the answer here. Data is CC BY-NC-SA 4.0 from sponsor.ajay.app.
 */
object SponsorBlock {
    private const val API = "https://sponsor.ajay.app/api/skipSegments"
    private const val TAG = "SponsorBlock"
    private const val CACHE_SIZE = 200

    data class Segment(val startMs: Long, val endMs: Long, val category: String, val uuid: String, val videoDurationMs: Long)

    /** A category as the settings list it, and as the "skipped" message names one. */
    data class Category(val label: String, val one: String)

    /** Every skippable category the API knows, by API name. */
    val CATEGORIES = linkedMapOf(
        "music_offtopic" to Category("Non-music sections", "non-music section"),
        "sponsor" to Category("Sponsors", "sponsor"),
        "selfpromo" to Category("Self-promotion", "self-promotion"),
        "interaction" to Category("Subscribe and like reminders", "reminder"),
        "intro" to Category("Intros", "intro"),
        "outro" to Category("Endcards and credits", "endcard"),
        "preview" to Category("Previews and recaps", "preview"),
        "filler" to Category("Filler and jokes", "filler"),
    )

    private val json = Json { ignoreUnknownKeys = true }
    private val cache = Collections.synchronizedMap(object : LinkedHashMap<String, List<Segment>>(32, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, List<Segment>>?) = size > CACHE_SIZE
    })

    /** Skippable segments of [videoId] in [categories]; empty when there are none or the lookup fails. */
    suspend fun segments(videoId: String, categories: Set<String>): List<Segment> {
        if (categories.isEmpty()) return emptyList()
        val key = "$videoId|${categories.sorted().joinToString(",")}"
        cache[key]?.let { return it }
        // One lookup per song, however many times it's asked while that's on its way: a song
        // starting asked four times over in the same second (measured, #119), each dropping
        // the last without stopping its request. This one runs on its own, so the asker
        // that's dropped doesn't take the answer away from the one that follows.
        val lookup = synchronized(inFlight) {
            inFlight[key] ?: lookups.async {
                runCatching { fetch(videoId, categories) }
                    .onFailure {
                        if (it is kotlinx.coroutines.CancellationException) throw it
                        Log.w(TAG, "lookup failed", it)
                    }
                    .getOrNull()
                    ?.also { cache[key] = it } // a failure is not cached: try again next time
            }.also { started ->
                inFlight[key] = started
                started.invokeOnCompletion { synchronized(inFlight) { if (inFlight[key] === started) inFlight.remove(key) } }
            }
        }
        return lookup.await() ?: emptyList()
    }

    private val inFlight = HashMap<String, kotlinx.coroutines.Deferred<List<Segment>?>>()
    private val lookups = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.SupervisorJob() + Dispatchers.IO)

    private fun fetch(videoId: String, categories: Set<String>): List<Segment> {
        val url = "$API/${hashPrefix(videoId)}".toHttpUrl().newBuilder()
            .addQueryParameter("categories", categories.joinToString(",", "[", "]") { "\"$it\"" })
            .addQueryParameter("actionTypes", "[\"skip\"]")
            .build()
        val request = Request.Builder().url(url).header("User-Agent", "Sonora/${BuildConfig.VERSION_NAME}").build()
        return Http.client.newCall(request).execute().use { r ->
            when {
                r.code == 404 -> emptyList() // nothing marked for any video with this prefix
                !r.isSuccessful -> throw java.io.IOException("SponsorBlock answered ${r.code}")
                else -> parse(r.body?.string().orEmpty(), videoId)
            }
        }
    }

    internal fun hashPrefix(videoId: String): String {
        com.sonora.core.RustCore.sponsorblockHashPrefix(videoId)?.let { return it }
        return MessageDigest.getInstance("SHA-256").digest(videoId.toByteArray())
            .joinToString("") { "%02x".format(it) }
            .take(4)
    }

    /** The segments for [videoId] out of a hash-prefix answer, in order (parsed by RustCore). */
    internal fun parse(body: String, videoId: String): List<Segment> {
        check(com.sonora.core.RustCore.available) { "RustCore unavailable for SponsorBlock.parse" }
        val arr = com.sonora.core.RustCore.sponsorblockParsePrefix(body, videoId) as? JsonArray ?: return emptyList()
        return arr.mapNotNull { el ->
            val o = el as? JsonObject ?: return@mapNotNull null
            val startMs = (o["start_ms"] as? JsonPrimitive)?.contentOrNull?.toLongOrNull() ?: return@mapNotNull null
            val endMs = (o["end_ms"] as? JsonPrimitive)?.contentOrNull?.toLongOrNull() ?: return@mapNotNull null
            if (endMs <= startMs) return@mapNotNull null
            val category = o.str("category").orEmpty()
            val uuid = o.str("uuid") ?: "$startMs-$endMs"
            val videoDurationMs = (o["video_duration_ms"] as? JsonPrimitive)?.contentOrNull?.toLongOrNull() ?: 0L
            Segment(startMs, endMs, category, uuid, videoDurationMs)
        }
    }

    /**
     * Whether [segment] was marked on the same upload that's playing: a
     * segment's own video length within two seconds of the player's, or
     * not given. Guards against a different cut sharing the id's segments.
     */
    fun fits(segment: Segment, playingDurationMs: Long): Boolean =
        segment.videoDurationMs <= 0 || playingDurationMs <= 0 || kotlin.math.abs(segment.videoDurationMs - playingDurationMs) <= 2_000

    /**
     * Of the segments [skipped] already, the ones that stay skipped with playback at
     * [atMs]: playback back before one's start (the song played again from the top,
     * say) skips it again, while a seek into one plays it, as that was asked for.
     */
    fun stillSkipped(skipped: Set<String>, segments: List<Segment>, atMs: Long): Set<String> =
        skipped.filterTo(HashSet()) { uuid -> segments.firstOrNull { it.uuid == uuid }?.let { atMs >= it.startMs } ?: true }

    private fun JsonObject.str(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull
}
