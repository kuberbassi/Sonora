package com.sonora.data

import java.util.Locale

/** Conservative metadata checks for discovery. This does not inspect artwork pixels. */
internal object DiscoveryFilter {
    private val adult = listOf(
        "pornhub", "xvideos", "xnxx", "xhamster", "porn video", "porn movie",
        "hentai video", "hentai porn", "xxx video", "sex video",
        "sex clip", "sex mms", "leaked mms", "nude video", "naked video",
        "adult porn", "adult sex", "desi sex video", "nangi video",
    )
    private val nonMusic = listOf(
        "full movie", "movie trailer", "web series full episode", "full web series",
        "full tv episode", "comedy skit", "prank video", "gameplay walkthrough",
        "news bulletin", "wrestling highlights",
    )

    private fun normalize(value: String): String = buildString(value.length + 2) {
        append(' ')
        var space = true
        value.lowercase(Locale.ROOT).forEach { c ->
            if (c.isLetterOrDigit()) { append(c); space = false }
            else if (!space) { append(' '); space = true }
        }
        if (!space) append(' ')
    }

    fun hide(title: String, artist: String, video: Boolean): Boolean {
        val titleText = normalize(title)
        val artistText = normalize(artist)
        fun contains(phrase: String) = titleText.contains(" $phrase ") || artistText.contains(" $phrase ")
        if (adult.any(::contains)) return true
        val movieSong = titleText.contains(" full movie song ") || titleText.contains(" full movie songs ")
        return video && nonMusic.any { phrase -> contains(phrase) && !(phrase == "full movie" && movieSong) }
    }
}
