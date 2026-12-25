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
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/**
 * Thread-safe Kotlin bridge to the shared Rust `sonora_core` library (`libsonora_core.so`).
 * Safely degrades to `available == false` in pure JVM unit tests or builds without native libs.
 */
object RustCore {
    private const val TAG = "RustCore"
    private val nativeHandle = NativeHandleGate()
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }
    private val mirrorScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val orderedMirrors = Channel<Pair<String, String>>(Channel.UNLIMITED)
    private val libraryProjection = Channel<LibraryProjectionInput>(Channel.CONFLATED)
    private val sessionMirror = SessionMirror { action, payload -> dispatchData(action, payload) != null }
    init {
        mirrorScope.launch {
            for ((action, payload) in orderedMirrors) dispatchData(action, payload)
        }
        mirrorScope.launch {
            for (first in libraryProjection) {
                var input = first
                for (attempt in 0..2) {
                    // A complete newer snapshot supersedes an older failed one.
                    input = libraryProjection.tryReceive().getOrNull() ?: input
                    val payload = LibraryProjectionPayload(
                        input.likes.map { LibraryProjectionLike(TrackPayload.from(it.toSong()), it.likedAt) },
                        input.playlists.map { LibraryProjectionPlaylist(it.id, it.name, it.songs.map { song -> TrackPayload.from(song.toSong()) }) },
                    )
                    if (dispatchData("project_android_library", json.encodeToString(payload)) != null) break
                    if (attempt < 2) kotlinx.coroutines.delay(1_000L * (attempt + 1))
                }
            }
        }
    }

    private fun loadHostLibraryForSandbox(): Boolean {
        val libPaths = System.getProperty("java.library.path").orEmpty().split(File.pathSeparator).filter { it.isNotBlank() }
        val mapped = System.mapLibraryName("sonora_core")
        val src = libPaths.asSequence().map { File(it, mapped) }.firstOrNull { it.isFile } ?: return false
        val ext = mapped.substringAfterLast('.', "so")
        val copy = File(System.getProperty("java.io.tmpdir"), "sonora_core_${java.util.UUID.randomUUID()}.$ext")
        return runCatching {
            src.copyTo(copy, overwrite = true)
            copy.deleteOnExit()
            System.load(copy.absolutePath)
            true
        }.getOrDefault(false)
    }

    val loaded: Boolean = run {
        val hostJni = System.getProperty("sonora.host.jni") == "true"
        val coreOk = runCatching { System.loadLibrary("sonora_core") }.fold(
            onSuccess = { true },
            onFailure = { err ->
                hostJni && err is UnsatisfiedLinkError &&
                    err.message?.contains("already loaded in another classloader") == true &&
                    loadHostLibraryForSandbox()
            },
        )
        // On Android, libsonora_core_jni.so bridges JNI; on host JVM tests, sonora_core exports JNI directly.
        val jniOk = runCatching { System.loadLibrary("sonora_core_jni") }.isSuccess
        coreOk && (jniOk || hostJni) &&
            runCatching { nativeIsLoaded() }.getOrDefault(false)
    }

    private fun ensureReady(): Boolean {
        if (!loaded) return false
        if (nativeHandle.use { true } == true) return true
        if (System.getProperty("sonora.host.jni") == "true") {
            var openedFresh = false
            val created = nativeHandle.open {
                val dir = File(
                    System.getProperty("java.io.tmpdir"),
                    "sonora_jvm_rust_${java.util.UUID.randomUUID()}",
                ).apply { mkdirs(); deleteOnExit() }
                runCatching { nativeInit(dir.absolutePath) }.getOrDefault(0L).also {
                    if (it != 0L) openedFresh = true
                }
            }
            if (openedFresh) {
                sessionMirror.update("set_ytm_session_cookie", """{"cookie":null}""")
            }
            return created != 0L
        }
        return false
    }

    val available: Boolean
        get() = ensureReady()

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
    private data class SubsonicArtistPageDto(val artist: SubsonicArtistDto, val albums: List<SubsonicAlbumDto>)

    @Serializable
    private data class SubsonicPlaylistPageDto(val playlist: SubsonicPlaylistDto, val songs: List<TrackPayload>)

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
    private data class FollowedArtistImport(
        val browse_id: String,
        val name: String,
        val thumbnail_url: String?,
        val known_release_ids: List<String>,
        val followed_at_ms: Long,
    )

    @Serializable
    private data class ImportFollowedArtistsPayload(val artists: List<FollowedArtistImport>)

    @Serializable
    private data class FollowArtistPayload(
        val browse_id: String,
        val name: String,
        val thumbnail_url: String? = null,
        val known_release_ids: List<String> = emptyList(),
    )

    @Serializable
    private data class UpdateFollowedKnownPayload(val browse_id: String, val known_release_ids: List<String>)

    @Serializable
    private data class BrowsePayload(val browse_id: String)

    @Serializable
    private data class ShowIdPayload(val show_id: String)

    @Serializable
    private data class QueryPayload(val query: String)

    @Serializable
    private data class PodcastQueryPayload(val query: String, val country: String? = null)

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
        val played_at_ms: Long? = null,
        val length_ms: Long? = null,
        val from_autoplay: Boolean = false,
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
        val created = nativeHandle.open {
            val dir = File(context.filesDir, "rust_core").apply { mkdirs() }
            runCatching { nativeInit(dir.absolutePath) }.getOrDefault(0L)
        }
        if (created != 0L) return true
        AppLog.add('W', TAG, "sonora_core_init returned null handle")
        return false
    }

    fun shutdown() {
        sessionMirror.reset()
        nativeHandle.close { h -> runCatching { nativeFree(h) } }
        sessionMirror.reset()
    }

    fun version(): String? = if (!loaded) null else runCatching { nativeVersion() }.getOrNull()

    fun snapshotJson(): String? {
        if (!ensureReady()) return null
        return nativeHandle.use { h -> runCatching { nativeSnapshotJson(h) }.getOrNull() }
    }

    fun dispatchRaw(action: String, payloadJson: String = "{}"): String? {
        if (!ensureReady() || !sessionMirror.allows(action)) return null
        return nativeHandle.use { h -> runCatching { nativeDispatchJson(h, action, payloadJson) }.getOrNull() }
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

    @Serializable private data class ConnectGroupPayload(val secret: String, val text: String? = null)

    /** Opening a message under a former group can fail normally. Do not log the payload. */
    fun connectGroupCipher(action: String, secret: String, text: String? = null): String? {
        val raw = dispatchRaw(action, json.encodeToString(ConnectGroupPayload(secret, text))) ?: return null
        return runCatching {
            val envelope = json.parseToJsonElement(raw).jsonObject
            if (envelope["ok"]?.jsonPrimitive?.booleanOrNull == true) envelope["data"]?.jsonPrimitive?.content else null
        }.getOrNull()
    }

    @Serializable private data class ConnectEventPayload(val key: String, val kind: Int, val tags: List<List<String>>, val content: String, val created_at: Long)

    fun signConnectEvent(key: ByteArray, kind: Int, tags: List<List<String>>, content: String): com.sonora.data.together.NostrEvent? {
        val encoded = java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(key)
        val payload = ConnectEventPayload(encoded, kind, tags, content, System.currentTimeMillis() / 1000)
        return (dispatchData("connect_event_sign", json.encodeToString(payload)) as? JsonObject)?.let(com.sonora.data.together.NostrEvent::parse)
    }

    fun verifyConnectEvent(event: com.sonora.data.together.NostrEvent): Boolean =
        dispatchData("connect_event_verify", event.toJson().toString())?.jsonPrimitive?.booleanOrNull == true

    @Serializable private data class ConnectGuardPayload(val my_id: String, val msg_json: String)
    @Serializable private data class ConnectFitPayload(val secret: String, val msg_json: String, val limit: Int)

    fun connectGuardReset(myId: String? = null) {
        if (!available) return
        val payload = if (myId != null) buildJsonObject { put("my_id", JsonPrimitive(myId)) }.toString() else "{}"
        dispatchData("connect_guard_reset", payload)
    }

    /** Returns "accept", "drop", "stale_leave", or null when native core is unavailable. */
    fun connectGuardAccept(myId: String, msgJson: String): String? {
        if (!available) return null
        val data = dispatchData(
            "connect_guard_accept",
            json.encodeToString(ConnectGuardPayload(myId, msgJson)),
        ) as? JsonObject ?: return null
        return data["decision"]?.jsonPrimitive?.content
    }

    fun connectFitMsg(secret: String, msgJson: String, limit: Int): String? {
        if (!available) return null
        val data = dispatchData(
            "connect_fit_msg",
            json.encodeToString(ConnectFitPayload(secret, msgJson, limit)),
        ) as? JsonObject ?: return null
        return data["sealed"]?.jsonPrimitive?.content
    }

    @Serializable
    private data class SyncSealPayload(
        val secret: String,
        val device_id: String,
        val chunk_index: Int,
        val doc_json: String,
        val created_at: Long,
    )

    @Serializable
    private data class SyncOpenPayload(
        val secret: String,
        val event: JsonElement,
    )

    @Serializable
    private data class SyncMergePayload(
        val local_json: String,
        val remote_json: String,
    )

    fun syncStatusJson(): JsonObject? {
        if (!available) return null
        return dispatchData("sync_status", "{}") as? JsonObject
    }

    fun syncSealChunk(secret: String, deviceId: String, chunkIndex: Int, docJson: String, createdAt: Long): com.sonora.data.together.NostrEvent? {
        if (!available) return null
        val payload = json.encodeToString(SyncSealPayload(secret, deviceId, chunkIndex, docJson, createdAt))
        return (dispatchData("sync_seal_chunk", payload) as? JsonObject)?.let(com.sonora.data.together.NostrEvent::parse)
    }

    fun syncOpenChunk(secret: String, event: com.sonora.data.together.NostrEvent): JsonObject? {
        if (!available) return null
        val payload = json.encodeToString(SyncOpenPayload(secret, json.parseToJsonElement(event.toJson().toString())))
        return dispatchData("sync_open_chunk", payload) as? JsonObject
    }

    fun syncMergeDocuments(localJson: String, remoteJson: String): JsonObject? {
        if (!available) return null
        val payload = json.encodeToString(SyncMergePayload(localJson, remoteJson))
        return dispatchData("sync_merge_documents", payload) as? JsonObject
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

    fun importHistory(records: List<com.sonora.data.history.PlayRecord>) {
        if (!available || records.isEmpty()) return
        mirrorScope.launch {
            val entries = records.map { record ->
                RecordPlayPayload(TrackPayload.from(record.toSong()), record.playedAt, record.listenedMs)
            }
            dispatchData("migrate_android_history", json.encodeToString(entries))
        }
    }

    fun recordListenOutcome(
        song: Song,
        heardMs: Long,
        lengthMs: Long? = null,
        fromAutoplay: Boolean = false,
        playedAtMs: Long? = null,
    ) {
        if (!available) return
        val payload = json.encodeToString(
            ListenOutcomePayload(
                track = TrackPayload.from(song),
                heard_ms = heardMs,
                played_at_ms = playedAtMs,
                length_ms = lengthMs ?: song.durationMillis().takeIf { it > 0L },
                from_autoplay = fromAutoplay,
            )
        )
        mirrorScope.launch { dispatchData("record_listen_outcome", payload) }
    }

    private data class LibraryProjectionInput(
        val likes: List<com.sonora.data.library.SongRef>,
        val playlists: List<com.sonora.data.library.LocalPlaylist>,
    )

    @Serializable private data class LibraryProjectionLike(val track: TrackPayload, val liked_at_ms: Long)
    @Serializable private data class LibraryProjectionPlaylist(val id: String, val name: String, val tracks: List<TrackPayload>)
    @Serializable private data class LibraryProjectionPayload(val likes: List<LibraryProjectionLike>, val playlists: List<LibraryProjectionPlaylist>)
    @Serializable private data class PlaylistAppendPayload(val existing: List<String>, val incoming: List<String>)

    fun projectLibrary(likes: List<com.sonora.data.library.SongRef>, playlists: List<com.sonora.data.library.LocalPlaylist>) {
        if (available) libraryProjection.trySend(LibraryProjectionInput(likes, playlists))
    }

    fun playlistAppendIndices(existing: List<String>, incoming: List<String>): List<Int>? {
        if (!available) return null
        val result = dispatchData("playlist_unique_append", json.encodeToString(PlaylistAppendPayload(existing, incoming))) ?: return null
        return runCatching { json.decodeFromJsonElement(ListSerializer(Int.serializer()), result) }.getOrNull()
    }

    @Serializable private data class HistoryIdentityPayload(val video_id: String, val played_at_ms: Long)
    @Serializable private data class HistorySectionPayload(val title: String, val tracks: List<TrackPayload>)
    @Serializable private data class AccountHistoryPlanPayload(val existing: List<HistoryIdentityPayload>, val sections: List<HistorySectionPayload>, val now: Long, val today: Long)

    fun planAccountHistory(existing: List<com.sonora.data.history.PlayRecord>, sections: List<Pair<String, List<Song>>>, now: Long, today: Long): List<com.sonora.data.history.PlayRecord>? {
        if (!available) return null
        val payload = AccountHistoryPlanPayload(existing.map { HistoryIdentityPayload(it.videoId, it.playedAt) }, sections.map { HistorySectionPayload(it.first, it.second.map(TrackPayload::from)) }, now, today)
        val result = dispatchData("plan_account_listens", json.encodeToString(payload)) ?: return null
        val sources = LinkedHashMap<String, Song>()
        sections.forEach { (_, songs) -> songs.forEach { sources.putIfAbsent(it.videoId, it) } }
        return runCatching {
            json.decodeFromJsonElement(ListSerializer(RecordPlayPayload.serializer()), result).map { entry ->
                val song = sources[entry.track.id] ?: entry.track.toSong()
                com.sonora.data.history.PlayRecord(song.videoId, song.title, song.artist, song.thumbnailUrl, song.durationText, song.albumName, entry.played_at_ms, entry.heard_ms, song.isExplicit, song.artistId, fromAccount = true)
            }
        }.getOrNull()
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
        sessionMirror.update("set_ytm_session_cookie", payload)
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

    fun searchRssPodcasts(query: String, country: String? = null): List<PodcastShow>? {
        if (!available) return null
        val payload = json.encodeToString(PodcastQueryPayload(query = query, country = country))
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

    internal fun followedArtistsImportPayload(artists: List<com.sonora.data.releases.NewReleases.Followed>): String {
        val entries = artists.map { FollowedArtistImport(it.browseId, it.name, it.thumbnailUrl, it.known.sorted(), it.followedAt) }
        return json.encodeToString(ImportFollowedArtistsPayload(entries))
    }

    fun importFollowedArtists(artists: List<com.sonora.data.releases.NewReleases.Followed>) {
        if (!available) return
        orderedMirrors.trySend("migrate_android_followed_artists" to followedArtistsImportPayload(artists))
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
        orderedMirrors.trySend("follow_artist" to payload)
    }

    fun updateFollowedKnown(browseId: String, knownReleaseIds: Collection<String>) {
        if (!available) return
        val payload = json.encodeToString(UpdateFollowedKnownPayload(browseId, knownReleaseIds.sorted()))
        orderedMirrors.trySend("update_followed_known" to payload)
    }

    fun unfollowArtist(browseId: String) {
        if (!available) return
        val payload = json.encodeToString(BrowsePayload(browse_id = browseId))
        orderedMirrors.trySend("unfollow_artist" to payload)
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
        sessionMirror.update("sync_subsonic_session_config", payload)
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

    fun subsonicArtist(id: String): Pair<Subsonic.Artist, List<Subsonic.Album>>? {
        if (!available) return null
        val data = dispatchData("subsonic_artist", json.encodeToString(IdPayload(id))) ?: return null
        val dto = runCatching { json.decodeFromJsonElement(SubsonicArtistPageDto.serializer(), data) }.getOrNull() ?: return null
        return dto.artist.toModel() to dto.albums.map { it.toModel() }
    }

    fun subsonicPlaylist(id: String): Pair<Subsonic.Playlist, List<Song>>? {
        if (!available) return null
        val data = dispatchData("subsonic_playlist", json.encodeToString(IdPayload(id))) ?: return null
        val dto = runCatching { json.decodeFromJsonElement(SubsonicPlaylistPageDto.serializer(), data) }.getOrNull() ?: return null
        return dto.playlist.toModel() to dto.songs.map { it.toSong() }
    }

    fun subsonicRandomSongs(size: Int = 50): List<Song>? {
        if (!available) return null
        val payload = json.encodeToString(SubsonicAlbumsPayload(list_type = "newest", size = size))
        val data = dispatchData("subsonic_random_songs", payload) ?: return null
        return runCatching { json.decodeFromJsonElement(ListSerializer(TrackPayload.serializer()), data).map { it.toSong() } }.getOrNull()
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

    fun togetherValidCode(code: String): Boolean? {
        if (!available) return null
        val payload = buildJsonObject { put("code", JsonPrimitive(code)) }.toString()
        val data = dispatchData("together_valid_code", payload)?.jsonObject ?: return null
        return data["valid"]?.jsonPrimitive?.content?.toBooleanStrictOrNull()
    }

    fun togetherPackVoice(frames: List<ByteArray>): ByteArray? {
        if (!available) return null
        val payload = buildJsonObject {
            put("frames", kotlinx.serialization.json.JsonArray(frames.map { frame ->
                kotlinx.serialization.json.JsonArray(frame.map { b -> JsonPrimitive(b.toInt() and 0xFF) })
            }))
        }.toString()
        val data = dispatchData("together_pack_voice", payload)?.jsonObject ?: return null
        val arr = data["packed"] as? kotlinx.serialization.json.JsonArray ?: return null
        return ByteArray(arr.size) { idx -> arr[idx].jsonPrimitive.content.toInt().toByte() }
    }

    fun togetherUnpackVoice(bytes: ByteArray): List<ByteArray>? {
        if (!available) return null
        val payload = buildJsonObject {
            put("data", kotlinx.serialization.json.JsonArray(bytes.map { b -> JsonPrimitive(b.toInt() and 0xFF) }))
        }.toString()
        val data = dispatchData("together_unpack_voice", payload)?.jsonObject ?: return null
        val frames = data["frames"] as? kotlinx.serialization.json.JsonArray ?: return null
        return frames.map { el ->
            val arr = el as? kotlinx.serialization.json.JsonArray ?: return null
            ByteArray(arr.size) { idx -> arr[idx].jsonPrimitive.content.toInt().toByte() }
        }
    }

    fun backupValidateDesktop(rawJson: String): JsonObject? {
        if (!available) return null
        return dispatchData("backup_validate", rawJson)?.jsonObject
    }

    fun parseMusicLink(url: String): JsonObject? {
        if (!available) return null
        val payload = buildJsonObject { put("url", JsonPrimitive(url)) }.toString()
        return dispatchData("parse_music_link", payload)?.jsonObject
    }

    fun telegramParseId(id: String): Pair<Long, Long>? {
        if (!available) return null
        val payload = json.encodeToString(IdPayload(id = id))
        val data = dispatchData("tg_parse_id", payload)?.jsonObject ?: return null
        if (data["valid"]?.jsonPrimitive?.content?.toBooleanStrictOrNull() != true) return null
        val chatId = data["chat_id"]?.jsonPrimitive?.content?.toLongOrNull() ?: return null
        val msgId = data["message_id"]?.jsonPrimitive?.content?.toLongOrNull() ?: return null
        return chatId to msgId
    }

    fun telegramCacheFilename(fileUniqueId: String, ext: String): String? {
        if (!available) return null
        val payload = buildJsonObject {
            put("file_unique_id", JsonPrimitive(fileUniqueId))
            put("ext", JsonPrimitive(ext))
        }.toString()
        val data = dispatchData("tg_cache_filename", payload)?.jsonObject ?: return null
        return data["filename"]?.jsonPrimitive?.content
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
