package com.sonora.data.links

import com.sonora.data.Http
import com.sonora.data.metadata.Deezer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runInterruptible
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.Request

/**
 * A song link from another service (Apple Music, Deezer, Tidal, Amazon
 * Music, SoundCloud, or a universal link page), read for the song's title
 * and artist so the same song can be found on YouTube Music. A Deezer track
 * is read from Deezer's own catalogue; anything else goes to UniTune, which
 * converts links between services.
 */
object MusicLinks {
    private const val UNITUNE = "https://api.unitune.art/v1-alpha.1/links"
    private val DEEZER_TRACK = Regex("""deezer\.com/(?:[a-z]{2}/)?track/(\d+)""")

    data class Found(val title: String, val artist: String)

    /** The link in [text] when it points at a service this can read, else null. */
    fun linkIn(text: String?): String? {
        if (text.isNullOrBlank()) return null
        check(com.sonora.core.RustCore.available) { "Rust core unavailable for MusicLinks.linkIn" }
        return com.sonora.core.RustCore.externalLinkInText(text)
    }

    /** The song [url] names, or null when neither Deezer nor UniTune knows it. */
    suspend fun resolve(url: String): Found? {
        DEEZER_TRACK.find(url)?.groupValues?.get(1)?.toLongOrNull()?.let { id ->
            Deezer.track(id)?.let { return Found(it.title, it.artist) }
        }
        val body = get(UNITUNE.toHttpUrl().newBuilder().addQueryParameter("url", url).build().toString()) ?: return null
        return parseUniTune(body)
    }

    /** UniTune's answer, shaped as Song.link's was: the entity the link named, with its title and artist. */
    internal fun parseUniTune(body: String): Found? {
        check(com.sonora.core.RustCore.available) { "Rust core unavailable for MusicLinks.parseUniTune" }
        val found = com.sonora.core.RustCore.parseUnituneFound(body) ?: return null
        return Found(found.first, found.second)
    }

    /**
     * Where else the song at [url] can be heard, by service ("spotify", "appleMusic",
     * "tidal"…): UniTune's links for it, each an https address. Empty when UniTune
     * doesn't know the song or can't be reached.
     */
    suspend fun platformLinks(url: String): Map<String, String> {
        val body = get(UNITUNE.toHttpUrl().newBuilder().addQueryParameter("url", url).build().toString()) ?: return emptyMap()
        return parsePlatforms(body)
    }

    /** UniTune's `linksByPlatform`, as Song.link shapes it: each platform's own page for the song. */
    internal fun parsePlatforms(body: String): Map<String, String> {
        check(com.sonora.core.RustCore.available) { "Rust core unavailable for MusicLinks.parsePlatforms" }
        return com.sonora.core.RustCore.parseUnitunePlatforms(body) ?: emptyMap()
    }

    private suspend fun get(url: String): String? = runInterruptible(Dispatchers.IO) {
        runCatching {
            Http.client.newCall(Request.Builder().url(url).header("User-Agent", "Sonora (+https://github.com/kuberbassi/Sonora)").build()).execute()
                .use { if (it.isSuccessful) it.body?.string() else null }
        }.getOrNull()
    }
}
