package com.sonora.core

import android.content.Context
import com.sonora.data.AppLog
import com.sonora.data.audiobooks.Audiobooks
import com.sonora.data.comments.SongComments
import com.sonora.data.model.Song
import com.sonora.data.model.durationMillis
import com.sonora.data.podcasts.PodcastEpisode
import com.sonora.data.podcasts.PodcastShow
import com.sonora.data.podcasts.PodcastShowPage
import com.sonora.data.subsonic.Subsonic
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * Thread-safe Kotlin bridge to the shared Rust `sonora_core` library (`libsonora_core.so`).
 * Safely degrades to `available == false` in pure JVM unit tests or builds without native libs.
 */
object RustCore {
    private const val TAG = "RustCore"
    private val lock = Any()
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }
    private val mirrorScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    @Volatile
    private var handle: Long = 0L

    val loaded: Boolean = run {
        val coreOk = runCatching { System.loadLibrary("sonora_core") }.isSuccess
        val jniOk = runCatching { System.loadLibrary("sonora_core_jni") }.isSuccess
        coreOk && jniOk && runCatching { nativeIsLoaded() }.getOrDefault(false)
    }

    val available: Boolean
        get() = loaded && handle != 0L

    @Serializable
    data class TrackPayload(
        val id: String,
        val title: String,
        val artist: String,
        val artist_id: String? = null,
        val album_name: String? = null,
        val album_id: String? = null,
        val duration_ms: Long? = null,
        val duration_text: String? = null,
        val thumbnail_url: String? = null,
        val is_explicit: Boolean = false,
        val queue_source: String? = null,
        val is_video: Boolean = false,
    ) {
        companion object {
            fun from(song: Song): TrackPayload = TrackPayload(
                id = song.videoId,
                title = song.title,
                artist = song.artist,
                artist_id = song.artistId,
                album_name = song.albumName,
                album_id = song.albumId,
                duration_ms = song.durationMillis().takeIf { it > 0L },
                duration_text = song.durationText,
                thumbnail_url = song.thumbnailUrl,
                is_explicit = song.isExplicit == true,
                queue_source = song.playbackSource,
                is_video = song.isVideo,
            )
        }

        fun toSong(): Song = Song(
            videoId = id,
            title = title,
            artist = artist,
            thumbnailUrl = thumbnail_url,
            durationText = duration_text,
            artistId = artist_id,
            albumId = album_id,
            albumName = album_name,
            isVideo = is_video,
            isExplicit = is_explicit,
            playbackSource = queue_source,
        )
    }

    @Serializable
    private data class PodcastShowDto(
        val browse_id: String,
        val title: String,
        val author: String = "",
        val thumbnail_url: String? = null,
        val description: String? = null,
    ) {
        fun toModel(): PodcastShow = PodcastShow(
            browseId = browse_id,
            title = title,
            author = author,
            thumbnailUrl = thumbnail_url,
            description = description,
        )
    }

    @Serializable
    private data class PodcastEpisodeDto(
        val video_id: String,
        val title: String,
        val show_title: String,
        val show_browse_id: String? = null,
        val thumbnail_url: String? = null,
        val description: String? = null,
        val published: String? = null,
        val duration_text: String? = null,
        val played_percent: Int = 0,
    ) {
        fun toModel(): PodcastEpisode = PodcastEpisode(
            videoId = video_id,
            title = title,
            showTitle = show_title,
            showBrowseId = show_browse_id,
            thumbnailUrl = thumbnail_url,
            description = description,
            published = published,
            durationText = duration_text,
            playedPercent = played_percent,
        )
    }

    @Serializable
    private data class PodcastShowPageDto(
        val show: PodcastShowDto,
        val episodes: List<PodcastEpisodeDto>,
        val continuation: String? = null,
    )

    @Serializable
    private data class SongCommentDto(
        val id: String,
        val author: String,
        val avatar_url: String? = null,
        val text: String,
        val published: String? = null,
        val likes: String? = null,
        val replies: String? = null,
        val by_creator: Boolean = false,
        val mine: Boolean = false,
        val likes_with_mine: String? = null,
        val liked: Boolean = false,
        val like_action: String? = null,
        val unlike_action: String? = null,
        val reply_params: String? = null,
        val delete_action: String? = null,
        val replies_token: String? = null,
        val is_reply: Boolean = false,
    ) {
        fun toModel(): SongComments.Comment = SongComments.Comment(
            id = id,
            author = author,
            avatarUrl = avatar_url,
            text = text,
            published = published,
            likes = likes,
            replies = replies,
            byCreator = by_creator,
            mine = mine,
            likesWithMine = likes_with_mine,
            liked = liked,
            likeAction = like_action,
            unlikeAction = unlike_action,
            replyParams = reply_params,
            deleteAction = delete_action,
            repliesToken = replies_token,
            isReply = is_reply,
        )
    }

    @Serializable
    private data class CommentPageDto(
        val comments: List<SongCommentDto>,
        val next: String? = null,
        val create_params: String? = null,
    )

    @Serializable
    private data class CommentThreadDto(
        val video_id: String,
        val first_token: String? = null,
        val turned_off: Boolean = false,
        val from_video: Boolean = false,
    )

    @Serializable
    data class SubsonicStatusDto(
        val connected: Boolean = false,
        val url: String? = null,
        val user: String? = null,
        val server_type: String? = null,
    )

    @Serializable
    private data class SubsonicServerConfigDto(
        val url: String,
        val user: String,
        val token: String,
        val salt: String,
        val server_type: String? = null,
    )

    @Serializable
    private data class SubsonicAlbumDto(
        val id: String,
        val name: String,
        val artist: String,
        val artist_id: String? = null,
        val cover: String? = null,
        val song_count: Int = 0,
        val year: Int? = null,
    ) {
        fun toModel(): Subsonic.Album = Subsonic.Album(id, name, artist, artist_id, cover, song_count, year)
    }

    @Serializable
    private data class SubsonicArtistDto(
        val id: String,
        val name: String,
        val cover: String? = null,
        val album_count: Int = 0,
    ) {
        fun toModel(): Subsonic.Artist = Subsonic.Artist(id, name, cover, album_count)
    }

    @Serializable
    private data class SubsonicPlaylistDto(
        val id: String,
        val name: String,
        val song_count: Int = 0,
        val cover: String? = null,
    ) {
        fun toModel(): Subsonic.Playlist = Subsonic.Playlist(id, name, song_count, cover)
    }

    @Serializable
    private data class SubsonicSearchResultsDto(
        val artists: List<SubsonicArtistDto>,
        val albums: List<SubsonicAlbumDto>,
        val songs: List<TrackPayload>,
    )

    @Serializable
    private data class SubsonicAlbumPageDto(
        val album: SubsonicAlbumDto,
        val songs: List<TrackPayload>,
    )

    @Serializable
    private data class AudiobookItemDto(
        val id: String,
        val title: String,
        val author: String,
        val runtime: String? = null,
        val cover_url: String = "",
    ) {
        fun toModel(): Audiobooks.Book = Audiobooks.Book(id = id, title = title, author = author, runtime = runtime)
    }

    @Serializable
    private data class AudiobookChapterDto(
        val id: String,
        val number: Int,
        val title: String,
        val duration_ms: Long,
    ) {
        fun toModel(): Audiobooks.Chapter = Audiobooks.Chapter(id = id, number = number, title = title, durationMs = duration_ms)
    }

    @Serializable
    private data class AudiobookPageDto(
        val book: AudiobookItemDto,
        val description: String? = null,
        val chapters: List<AudiobookChapterDto>,
    )

    @Serializable
    private data class CookiePayload(val cookie: String? = null)

    @Serializable
    private data class SyncSubsonicPayload(val config: SubsonicServerConfigDto? = null)

    @Serializable
    private data class FollowArtistPayload(
        val browse_id: String,
        val name: String,
        val thumbnail_url: String? = null,
        val known_release_ids: List<String> = emptyList(),
    )

    @Serializable
    private data class BrowsePayload(val browse_id: String)

    @Serializable
    private data class ShowIdPayload(val show_id: String)

    @Serializable
    private data class QueryPayload(val query: String)

    @Serializable
    private data class VideoIdPayload(val video_id: String)

    @Serializable
    private data class TokenPayload(val continuation_token: String)

    @Serializable
    private data class SubsonicAlbumsPayload(val list_type: String, val size: Int)

    @Serializable
    private data class SubsonicAlbumPayload(val album_id: String)

    @Serializable
    private data class SongIdPayload(val song_id: String)

    @Serializable
    private data class SubsonicCoverPayload(val cover_ref: String, val size: Int)

    @Serializable
    private data class SubsonicScrobblePayload(val song_id: String, val time_ms: Long, val submission: Boolean)

    @Serializable
    private data class AudiobooksSearchPayload(val query: String? = null, val page: Int)

    @Serializable
    private data class IdPayload(val id: String)

    @Serializable
    private data class ChapterIdPayload(val chapter_id: String)

    @Serializable
    data class AutoEqEntryDto(
        val name: String,
        val source: String,
        val path: String,
    )

    @Serializable
    data class ParametricBandDto(
        val freq_hz: Double,
        val gain_db: Double,
        val q: Double,
        val kind: String,
        val enabled: Boolean = true,
    )

    @Serializable
    data class AutoEqProfileDto(
        val name: String,
        val source: String,
        val preamp_db: Float,
        val bands: List<ParametricBandDto>,
    )

    @Serializable
    private data class RecordPlayPayload(
        val track: TrackPayload,
        val played_at_ms: Long,
        val heard_ms: Long,
    )

    @Serializable
    private data class ListenOutcomePayload(
        val track: TrackPayload,
        val heard_ms: Long,
        val length_ms: Long? = null,
        val from_autoplay: Boolean = false,
    )

    @Serializable
    private data class SetLikePayload(
        val track: TrackPayload,
        val liked: Boolean,
    )

    @Serializable
    private data class OriginImpressionPayload(
        val origin_key: String,
        val started: Boolean,
    )

    @Serializable
    private data class SongTraitsBody(
        val bpm: Float?,
        val camelot: Int?,
        val minor: Boolean?,
        val energy: Float,
        val reads: Int = 1,
    )

    @Serializable
    private data class RecordTraitsPayload(
        val video_id: String,
        val traits: SongTraitsBody,
    )

    @Serializable
    private data class AutoEqSearchPayload(
        val query: String,
        val limit: Int,
    )

    fun init(context: Context): Boolean {
        if (!loaded) {
            AppLog.add('W', TAG, "Native Rust core libraries not packaged; falling back to Kotlin path")
            return false
        }
        synchronized(lock) {
            if (handle != 0L) return true
            val dir = File(context.filesDir, "rust_core").apply { mkdirs() }
            val created = runCatching { nativeInit(dir.absolutePath) }.getOrDefault(0L)
            handle = created
            if (created != 0L) {
                AppLog.add('I', TAG, "Initialized shared Rust SonoraCore v${version().orEmpty()} at ${dir.absolutePath}")
                return true
            }
            AppLog.add('W', TAG, "sonora_core_init returned null handle")
            return false
        }
    }

    fun shutdown() {
        synchronized(lock) {
            if (handle != 0L) {
                runCatching { nativeFree(handle) }
                handle = 0L
            }
        }
    }

    fun version(): String? = if (!loaded) null else runCatching { nativeVersion() }.getOrNull()

    fun snapshotJson(): String? {
        val h = handle
        if (!loaded || h == 0L) return null
        return runCatching { nativeSnapshotJson(h) }.getOrNull()
    }

    fun dispatchRaw(action: String, payloadJson: String = "{}"): String? {
        val h = handle
        if (!loaded || h == 0L) return null
        return runCatching { nativeDispatchJson(h, action, payloadJson) }.getOrNull()
    }

    /** Calls a C-ABI action and returns the unwrapped `data` element when `ok == true`. */
    fun dispatchData(action: String, payloadJson: String = "{}"): JsonElement? {
        val raw = dispatchRaw(action, payloadJson) ?: return null
        val root = runCatching { json.parseToJsonElement(raw).jsonObject }.getOrNull() ?: return null
        if (root["ok"]?.jsonPrimitive?.booleanOrNull != true) {
            val err = root["error"]?.jsonPrimitive?.content ?: "unknown error"
            AppLog.add('W', TAG, "Action $action failed: $err")
            return null
        }
        return root["data"]
    }

    fun evaluateQueuePreload(unmetered: Boolean, boost: Boolean): JsonObject? {
        val payload = """{"unmetered":$unmetered,"boost":$boost}"""
        return dispatchData("evaluate_queue_preload", payload)?.jsonObject
    }

    fun recordSongTraits(
        videoId: String,
        bpm: Float?,
        camelot: Int?,
        minor: Boolean?,
        energy: Float,
        reads: Int = 1,
    ) {
        if (!available) return
        val payload = json.encodeToString(
            RecordTraitsPayload(
                video_id = videoId,
                traits = SongTraitsBody(bpm = bpm, camelot = camelot, minor = minor, energy = energy, reads = reads),
            )
        )
        mirrorScope.launch { dispatchData("record_song_traits", payload) }
    }

    fun recordPlay(song: Song, playedAtMs: Long, heardMs: Long) {
        if (!available) return
        val payload = json.encodeToString(
            RecordPlayPayload(
                track = TrackPayload.from(song),
                played_at_ms = playedAtMs,
                heard_ms = heardMs,
            )
        )
        mirrorScope.launch { dispatchData("record_play", payload) }
    }

    fun recordListenOutcome(
        song: Song,
        heardMs: Long,
        lengthMs: Long? = null,
        fromAutoplay: Boolean = false,
    ) {
        if (!available) return
        val payload = json.encodeToString(
            ListenOutcomePayload(
                track = TrackPayload.from(song),
                heard_ms = heardMs,
                length_ms = lengthMs ?: song.durationMillis().takeIf { it > 0L },
                from_autoplay = fromAutoplay,
            )
        )
        mirrorScope.launch { dispatchData("record_listen_outcome", payload) }
    }

    fun setLiked(song: Song, liked: Boolean) {
        if (!available) return
        val payload = json.encodeToString(SetLikePayload(track = TrackPayload.from(song), liked = liked))
        mirrorScope.launch { dispatchData("set_liked", payload) }
    }

    fun recordOriginImpression(originKey: String, started: Boolean) {
        if (!available) return
        val payload = json.encodeToString(OriginImpressionPayload(origin_key = originKey, started = started))
        mirrorScope.launch { dispatchData("record_origin_impression", payload) }
    }

    fun planAutomixJson(durationMs: Long): JsonObject? {
        val payload = """{"duration_ms":$durationMs}"""
        return dispatchData("plan_automix", payload)?.jsonObject
    }

    fun searchAutoEqEntries(query: String, limit: Int = 60): List<AutoEqEntryDto>? {
        if (!available) return null
        val payload = json.encodeToString(AutoEqSearchPayload(query = query, limit = limit))
        val data = dispatchData("autoeq_search", payload) ?: return null
        return runCatching { json.decodeFromJsonElement(kotlinx.serialization.builtins.ListSerializer(AutoEqEntryDto.serializer()), data) }.getOrNull()
    }

    fun loadAutoEqProfile(name: String, source: String, path: String): AutoEqProfileDto? {
        if (!available) return null
        val payload = json.encodeToString(AutoEqEntryDto(name = name, source = source, path = path))
        val data = dispatchData("autoeq_load", payload) ?: return null
        return runCatching { json.decodeFromJsonElement(AutoEqProfileDto.serializer(), data) }.getOrNull()
    }

    fun setYtmCookie(cookie: String?) {
        if (!available) return
        val payload = json.encodeToString(CookiePayload(cookie = cookie))
        mirrorScope.launch { dispatchData("set_ytm_cookie", payload) }
    }

    fun browsePodcastShow(showId: String): PodcastShowPage? {
        if (!available) return null
        val payload = json.encodeToString(ShowIdPayload(show_id = showId))
        val data = dispatchData("browse_podcast_show", payload) ?: return null
        val dto = runCatching { json.decodeFromJsonElement(PodcastShowPageDto.serializer(), data) }.getOrNull() ?: return null
        return PodcastShowPage(
            show = dto.show.toModel(),
            episodes = dto.episodes.map { it.toModel() },
            continuation = dto.continuation,
        )
    }

    fun searchRssPodcasts(query: String): List<PodcastShow>? {
        if (!available) return null
        val payload = json.encodeToString(QueryPayload(query = query))
        val data = dispatchData("search_rss_podcasts", payload) ?: return null
        return runCatching {
            json.decodeFromJsonElement(ListSerializer(PodcastShowDto.serializer()), data).map { it.toModel() }
        }.getOrNull()
    }

    fun openCommentThread(videoId: String): SongComments.Thread? {
        if (!available) return null
        val payload = json.encodeToString(VideoIdPayload(video_id = videoId))
        val data = dispatchData("open_comment_thread", payload) ?: return null
        val dto = runCatching { json.decodeFromJsonElement(CommentThreadDto.serializer(), data) }.getOrNull() ?: return null
        return SongComments.Thread(
            videoId = dto.video_id,
            first = dto.first_token,
            turnedOff = dto.turned_off,
            fromVideo = dto.from_video,
        )
    }

    fun fetchCommentPage(token: String): SongComments.Page? {
        if (!available) return null
        val payload = json.encodeToString(TokenPayload(continuation_token = token))
        val data = dispatchData("fetch_comment_page", payload) ?: return null
        val dto = runCatching { json.decodeFromJsonElement(CommentPageDto.serializer(), data) }.getOrNull() ?: return null
        return SongComments.Page(
            comments = dto.comments.map { it.toModel() },
            next = dto.next,
            createParams = dto.create_params,
        )
    }

    fun followArtist(
        browseId: String,
        name: String,
        thumbnailUrl: String?,
        knownReleaseIds: Collection<String> = emptyList(),
    ) {
        if (!available) return
        val payload = json.encodeToString(
            FollowArtistPayload(
                browse_id = browseId,
                name = name,
                thumbnail_url = thumbnailUrl,
                known_release_ids = knownReleaseIds.toList(),
            )
        )
        mirrorScope.launch { dispatchData("follow_artist", payload) }
    }

    fun unfollowArtist(browseId: String) {
        if (!available) return
        val payload = json.encodeToString(BrowsePayload(browse_id = browseId))
        mirrorScope.launch { dispatchData("unfollow_artist", payload) }
    }

    fun syncSubsonicConfig(server: Subsonic.Server?) {
        if (!available) return
        val cfg = server?.let {
            SubsonicServerConfigDto(
                url = it.url,
                user = it.user,
                token = it.token,
                salt = it.salt,
                server_type = it.type,
            )
        }
        val payload = json.encodeToString(SyncSubsonicPayload(config = cfg))
        mirrorScope.launch { dispatchData("sync_subsonic_config", payload) }
    }

    fun subsonicStatus(): SubsonicStatusDto? {
        if (!available) return null
        val data = dispatchData("subsonic_status", "{}") ?: return null
        return runCatching { json.decodeFromJsonElement(SubsonicStatusDto.serializer(), data) }.getOrNull()
    }

    fun subsonicAlbums(listType: String = "newest", size: Int = 40): List<Subsonic.Album>? {
        if (!available) return null
        val payload = json.encodeToString(SubsonicAlbumsPayload(list_type = listType, size = size))
        val data = dispatchData("subsonic_albums", payload) ?: return null
        return runCatching {
            json.decodeFromJsonElement(ListSerializer(SubsonicAlbumDto.serializer()), data).map { it.toModel() }
        }.getOrNull()
    }

    fun subsonicAlbum(albumId: String): Pair<Subsonic.Album, List<Song>>? {
        if (!available) return null
        val payload = json.encodeToString(SubsonicAlbumPayload(album_id = albumId))
        val data = dispatchData("subsonic_album", payload) ?: return null
        val dto = runCatching { json.decodeFromJsonElement(SubsonicAlbumPageDto.serializer(), data) }.getOrNull() ?: return null
        return dto.album.toModel() to dto.songs.map { it.toSong() }
    }

    fun subsonicArtists(): List<Subsonic.Artist>? {
        if (!available) return null
        val data = dispatchData("subsonic_artists", "{}") ?: return null
        return runCatching {
            json.decodeFromJsonElement(ListSerializer(SubsonicArtistDto.serializer()), data).map { it.toModel() }
        }.getOrNull()
    }

    fun subsonicPlaylists(): List<Subsonic.Playlist>? {
        if (!available) return null
        val data = dispatchData("subsonic_playlists", "{}") ?: return null
        return runCatching {
            json.decodeFromJsonElement(ListSerializer(SubsonicPlaylistDto.serializer()), data).map { it.toModel() }
        }.getOrNull()
    }

    fun subsonicSearch(query: String): Subsonic.Results? {
        if (!available) return null
        val payload = json.encodeToString(QueryPayload(query = query))
        val data = dispatchData("subsonic_search", payload) ?: return null
        val dto = runCatching { json.decodeFromJsonElement(SubsonicSearchResultsDto.serializer(), data) }.getOrNull() ?: return null
        return Subsonic.Results(
            artists = dto.artists.map { it.toModel() },
            albums = dto.albums.map { it.toModel() },
            songs = dto.songs.map { it.toSong() },
        )
    }

    fun subsonicStreamUrl(songId: String): String? {
        if (!available) return null
        val payload = json.encodeToString(SongIdPayload(song_id = songId))
        val data = dispatchData("subsonic_stream_url", payload)?.jsonObject ?: return null
        return data["url"]?.jsonPrimitive?.content
    }

    fun subsonicResolveCoverUrl(coverRef: String, size: Int = 600): String? {
        if (!available) return null
        val payload = json.encodeToString(SubsonicCoverPayload(cover_ref = coverRef, size = size))
        val data = dispatchData("subsonic_resolve_cover_url", payload)?.jsonObject ?: return null
        return data["url"]?.jsonPrimitive?.content
    }

    fun subsonicScrobble(songId: String, timeMs: Long, submission: Boolean) {
        if (!available) return
        val payload = json.encodeToString(SubsonicScrobblePayload(song_id = songId, time_ms = timeMs, submission = submission))
        mirrorScope.launch { dispatchData("subsonic_scrobble", payload) }
    }

    fun searchAudiobooks(query: String?, page: Int = 1): List<Audiobooks.Book>? {
        if (!available) return null
        val payload = json.encodeToString(AudiobooksSearchPayload(query = query, page = page))
        val data = dispatchData("search_audiobooks", payload) ?: return null
        return runCatching {
            json.decodeFromJsonElement(ListSerializer(AudiobookItemDto.serializer()), data).map { it.toModel() }
        }.getOrNull()
    }

    fun fetchAudiobook(id: String): Audiobooks.BookPage? {
        if (!available) return null
        val payload = json.encodeToString(IdPayload(id = id))
        val data = dispatchData("fetch_audiobook", payload) ?: return null
        val dto = runCatching { json.decodeFromJsonElement(AudiobookPageDto.serializer(), data) }.getOrNull() ?: return null
        return Audiobooks.BookPage(
            book = dto.book.toModel(),
            description = dto.description,
            readers = null,
            chapters = dto.chapters.map { it.toModel() },
        )
    }

    fun audiobookChapterUrl(chapterId: String): String? {
        if (!available) return null
        val payload = json.encodeToString(ChapterIdPayload(chapter_id = chapterId))
        val data = dispatchData("audiobook_chapter_url", payload)?.jsonObject ?: return null
        return data["url"]?.jsonPrimitive?.content
    }

    @JvmStatic
    private external fun nativeIsLoaded(): Boolean

    @JvmStatic
    private external fun nativeVersion(): String?

    @JvmStatic
    private external fun nativeInit(dataDir: String): Long

    @JvmStatic
    private external fun nativeFree(handle: Long)

    @JvmStatic
    private external fun nativeSnapshotJson(handle: Long): String?

    @JvmStatic
    private external fun nativeDispatchJson(handle: Long, action: String, payloadJson: String): String?
}
