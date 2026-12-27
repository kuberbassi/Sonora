package com.sonora.data.model

/** Playable track model shared across catalogue, local, and download rows. */
@kotlinx.serialization.Serializable
data class Song(
    val videoId: String,
    val title: String,
    val artist: String,
    val thumbnailUrl: String?,
    val durationText: String? = null,
    val artistId: String? = null,
    val albumId: String? = null,
    val albumName: String? = null,
    val isVideo: Boolean = false,
    /** Keeps converted music videos flagged as video-origin for AutoMix rules. */
    val isVideoOrigin: Boolean = isVideo,
    /** Playlist entry ID (distinct from [videoId] for duplicate songs and removals). */
    val setVideoId: String? = null,
    val fromAutoplay: Boolean = false,
    val radioName: String? = null,
    val localUri: String? = null,
    val downloadFormat: String? = null,
    /** Backing filesystem path for [localUri] when MediaStore exposes one. */
    val localPath: String? = null,
    val localDateAddedSeconds: Long? = null,
    val localDateModifiedSeconds: Long? = null,
    /** Optional non-YouTube quality hint (`LOSSLESS`, `HIGH`, `LOW`) used before URL lookup. */
    val sourceQuality: String? = null,
    val isExplicit: Boolean? = null,
    val playbackSource: String? = null,
    val playbackSourceType: PlaybackSourceType? = null,
    val playbackSourceId: String? = null,
    val smartShuffle: Boolean = false,
    val queueTier: QueueTier = QueueTier.CONTEXT,
    val queueSource: String? = null,
)

enum class QueueTier { CONTEXT, USER, AUTOPLAY }

fun Song.artworkAt(px: Int): String? = thumbnailUrl.artworkAt(px)

/** Matches by exact title + artist for now-playing highlights (queue rows match by index). */
fun Song.isSameTrackAs(other: Song?): Boolean {
    other ?: return false
    return title == other.title && artist == other.artist
}

fun Song.durationMillis(): Long = durationText.durationMillis()

/** Formats ms as `M:SS` or `H:MM:SS` in ROOT locale so [durationMillis] always parses it back. */
fun durationTextOf(ms: Long): String {
    val s = (ms / 1000).coerceAtLeast(0)
    return if (s >= 3600) String.format(java.util.Locale.ROOT, "%d:%02d:%02d", s / 3600, (s / 60) % 60, s % 60)
    else String.format(java.util.Locale.ROOT, "%d:%02d", s / 60, s % 60)
}

fun String?.durationMillis(): Long {
    val parts = this?.trim()?.takeIf { it.isNotEmpty() }?.split(":") ?: return 0L
    val numbers = parts.map { it.trim().toLongOrNull() ?: return 0L }
    val seconds = when (numbers.size) {
        2 -> numbers[0] * 60 + numbers[1]
        3 -> numbers[0] * 3_600 + numbers[1] * 60 + numbers[2]
        else -> return 0L
    }
    return (seconds * 1_000).coerceAtLeast(0L)
}

/** Rewrites cover URL size hints per CDN (YouTube, Apple <=3000, Deezer <=1200, CAA). */
fun String?.artworkAt(px: Int): String? = this?.let { url ->
    when {
        ".ytimg.com/" in url && YOUTUBE_THUMBNAIL.matches(url) -> videoThumbnailAt(url, px)
        ".mzstatic.com/" in url -> url.replace(APPLE_SIZE, "/${px.coerceAtMost(3000)}x${px.coerceAtMost(3000)}bb.jpg")
        ".dzcdn.net/" in url -> url.replace(DEEZER_SIZE, "/${px.coerceAtMost(1200)}x${px.coerceAtMost(1200)}-")
        "coverartarchive.org/" in url && !url.endsWith("-500") -> url.replace(CAA_SIZE, "/front-${if (px <= 250) 250 else if (px <= 500) 500 else 1200}")
        else -> url.replace(SIZE_HINT, "w$px-h$px")
    }
}

/** Upgrades 4:3 `default` thumbnails to `hqdefault` only (higher sizes can 404). */
internal fun videoThumbnailAt(url: String, px: Int): String {
    val m = YOUTUBE_THUMBNAIL.matchEntire(url) ?: return url
    val (base, name, ext) = m.destructured
    if (name != "default" || px <= 120) return url
    return "${base}hqdefault.$ext"
}

private val YOUTUBE_THUMBNAIL = Regex("""(https?://i\d?\.ytimg.com/vi(?:_webp)?/[\w-]+/)(\w+)\.(jpg|webp)(?:\?.*)?""")
private val SIZE_HINT = Regex("""w\d+-h\d+""")
private val APPLE_SIZE = Regex("""/\d+x\d+[a-z]*\.(?:jpg|jpeg|png|webp)$""")
private val DEEZER_SIZE = Regex("""/\d+x\d+-""")
private val CAA_SIZE = Regex("""/front-\d+$""")

const val ROW_ART_PX = 160
const val CARD_ART_PX = 480
const val HEADER_ART_PX = 720
const val NOTIFICATION_ART_PX = 960
const val PLAYER_ART_PX = 1200

enum class BrowseType { ALBUM, ARTIST, PLAYLIST, OTHER }

enum class PlaybackSourceType {
    HOME,
    SEARCH,
    HISTORY,
    REPLAY,
    EXPLORE,
    BROWSE,
    SHARED_LINK,
    QUEUE,
}

data class BrowseItem(
    val browseId: String,
    val title: String,
    val subtitle: String,
    val thumbnailUrl: String?,
    val type: BrowseType,
    val explicit: Boolean = false,
)

sealed interface SearchResult {
    data class TopTrack(val song: Song) : SearchResult
    data class Track(val song: Song) : SearchResult
    data class Browse(val item: BrowseItem) : SearchResult
}

enum class SearchFilter(val label: String, val params: String?) {
    ALL("All", null),
    SONGS("Songs", "EgWKAQIIAWoKEAkQChAFEAMQBA=="),
    VIDEOS("Videos", "EgWKAQIQAWoKEAkQChAFEAMQBA=="),
    ALBUMS("Albums", "EgWKAQIYAWoKEAkQChAFEAMQBA=="),
    ARTISTS("Artists", "EgWKAQIgAWoKEAkQChAFEAMQBA=="),
    PLAYLISTS("Playlists", "EgWKAQIoAWoKEAkQChAFEAMQBA=="),
}

@kotlinx.serialization.Serializable
data class ShelfItem(
    val title: String,
    val subtitle: String,
    val thumbnailUrl: String?,
    val videoId: String?,
    val browseId: String?,
    val explicit: Boolean = false,
    val video: Boolean = false,
)

data class Account(
    val name: String,
    val email: String,
    val thumbnailUrl: String?,
)

/** Google account channel or delegated brand channel (`pageId` / `dataSyncId`). */
data class AccountChannel(
    val name: String,
    val subtitle: String,
    val thumbnailUrl: String?,
    val pageId: String?,
    val dataSyncId: String?,
    val activeOnWeb: Boolean,
) {
    val key: String get() = pageId ?: dataSyncId ?: name
}

@kotlinx.serialization.Serializable
data class HomeShelf(
    val title: String,
    val items: List<ShelfItem>,
    val subtitle: String = "",
    val moreBrowseId: String? = null,
    val moreParams: String? = null,
    val personal: Boolean = false,
    val videos: Boolean = false,
)

data class HomeFeed(
    val shelves: List<HomeShelf>,
    val continuation: String?,
)

data class MoodGenreSection(
    val title: String,
    val items: List<MoodGenre>,
)

data class MoodGenre(
    val title: String,
    val browseId: String,
    val params: String?,
    val thumbnailUrl: String? = null,
)

data class LibraryPage(
    val likedSongs: List<Song>,
    val librarySongs: List<Song>,
    val shelves: List<HomeShelf>,
    val likedContinuation: String? = null,
) {
    val isEmpty: Boolean
        get() = likedSongs.isEmpty() && librarySongs.isEmpty() && shelves.isEmpty()
}

data class DetailPage(
    val browseId: String,
    val title: String,
    val subtitle: String,
    val thumbnailUrl: String?,
    val songs: UiState<List<Song>>,
    val type: BrowseType = BrowseType.OTHER,
    val sections: List<HomeShelf> = emptyList(),
    val suggestedSongs: List<Song> = emptyList(),
    val library: LibraryState? = null,
    val description: String? = null,
    val subscriberCountText: String? = null,
    val monthlyListenerCount: String? = null,
    val subscription: SubscriptionState? = null,
)

/** Backing playlist ID (`OLAK5uy_...`) needed to save/unsave a release. */
data class LibraryState(
    val playlistId: String,
    val saved: Boolean,
)

data class SubscriptionState(
    val channelId: String,
    val subscribed: Boolean,
)

data class ArtistPage(
    val songs: List<Song>,
    val moreSongsBrowseId: String?,
    val sections: List<HomeShelf>,
    val thumbnailUrl: String? = null,
    val name: String? = null,
    val description: String? = null,
    val subscriberCountText: String? = null,
    val monthlyListenerCount: String? = null,
    val subscription: SubscriptionState? = null,
    val videoShelves: List<HomeShelf> = emptyList(),
)

/** Explicit thumbs state; [INDIFFERENT] clears a rating (`like/removelike`). */
enum class LikeStatus { LIKE, DISLIKE, INDIFFERENT }

enum class PlaylistPrivacy(val label: String, val apiValue: String) {
    PRIVATE("Private", "PRIVATE"),
    UNLISTED("Unlisted", "UNLISTED"),
    PUBLIC("Public", "PUBLIC"),
    ;

    val linkWorks: Boolean get() = this != PRIVATE

    companion object {
        fun fromApi(value: String?): PlaylistPrivacy? = entries.firstOrNull { it.apiValue == value }
    }
}

data class UserPlaylist(
    val playlistId: String,
    val title: String,
    val subtitle: String,
    val thumbnailUrl: String?,
) {
    val browseId: String get() = "VL$playlistId"
}

/** Null [likeStatus] means YouTube omitted rating state (distinct from [LikeStatus.INDIFFERENT]). */
data class SongMenu(
    val likeStatus: LikeStatus?,
    val inLibrary: Boolean,
    val addToLibraryToken: String?,
    val removeFromLibraryToken: String?,
)

sealed interface UiState<out T> {
    data object Loading : UiState<Nothing>
    data class Success<T>(val data: T) : UiState<T>
    data class Error(val message: String) : UiState<Nothing>
}
