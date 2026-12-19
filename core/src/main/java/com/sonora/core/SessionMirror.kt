package com.sonora.core

/** Serializes local session updates and blocks dependent reads if an update fails. */
internal class SessionMirror(private val dispatch: (String, String) -> Boolean) {
    private val lock = Any()
    @Volatile private var youtubeReady = false
    @Volatile private var subsonicReady = false

    fun update(action: String, payload: String) = synchronized(lock) {
        when (action) {
            "set_ytm_session_cookie" -> {
                youtubeReady = false
                youtubeReady = dispatch(action, payload)
            }
            "sync_subsonic_session_config" -> {
                subsonicReady = false
                subsonicReady = dispatch(action, payload)
            }
            else -> dispatch(action, payload)
        }
    }

    fun reset() = synchronized(lock) {
        youtubeReady = false
        subsonicReady = false
    }

    fun allows(action: String): Boolean = when {
        action.startsWith("subsonic_") -> subsonicReady
        action in YOUTUBE_READS -> youtubeReady
        else -> true
    }

    private companion object {
        val YOUTUBE_READS = setOf(
            "search_all", "browse", "resolve_stream", "fetch_home_recommendations",
            "browse_podcast_show", "open_comment_thread", "fetch_comment_page", "check_followed_releases",
        )
    }
}
