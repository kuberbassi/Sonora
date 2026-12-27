package com.sonora.data.library

import android.content.Context
import com.sonora.data.DebugLog as Log
import com.sonora.data.account.AccountStore
import com.sonora.data.innertube.Innertube
import com.sonora.data.isYouTubeId
import com.sonora.data.model.LikeStatus
import com.sonora.data.model.PlaylistPrivacy
import com.sonora.data.model.Song
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement

internal fun actParts(artist: String): List<String> {
    val parts = ArrayList<String>()
    val singer = StringBuilder()
    actWords(artist).forEach { word ->
        if (word in guests) {
            if (singer.isNotEmpty()) parts += singer.toString()
            singer.setLength(0)
        } else {
            singer.append(word)
        }
    }
    if (singer.isNotEmpty()) parts += singer.toString()
    return parts
}

/** True when both credits refer to the same act (ignoring articles, diacritics, and guest splits). */
internal fun sameArtist(one: String, other: String): Boolean {
    val mine = actParts(one).map(::unaccented)
    val theirs = actParts(other).map(::unaccented)
    if (mine.isEmpty() || theirs.isEmpty()) return false
    return mine.any { it in theirs } || aLetterOrTwoLeftOut(mine, theirs)
}

private fun aLetterOrTwoLeftOut(one: List<String>, other: List<String>): Boolean {
    val longest = maxOf(one.maxOf { it.length }, other.maxOf { it.length })
    if (longest < 4) return false
    val room = if (longest <= 8) 1 else 2
    return one.any { mine -> other.any { theirs -> leftOut(mine, theirs, room) } }
}

private fun leftOut(one: String, other: String, room: Int): Boolean {
    val fewer = if (one.length <= other.length) one else other
    val more = if (one.length <= other.length) other else one
    if (more.length - fewer.length > room) return false
    var at = 0
    for (letter in more) if (at < fewer.length && fewer[at] == letter) at++
    return at == fewer.length
}

internal class SongNames(songs: List<SongRef> = emptyList()) {
    private val byTitle = HashMap<String, MutableList<String>>()

    init {
        songs.forEach { add(it) }
    }

    fun add(song: SongRef) {
        byTitle.getOrPut(songTitle(song.title)) { mutableListOf() } += song.artist
    }

    fun add(song: Song) = add(SongRef.of(song))

    fun holds(title: String, artist: String): Boolean {
        val singers = byTitle[songTitle(title)] ?: return false
        return artist.isBlank() || singers.any { sameArtist(artist, it) }
    }
}

private val guests = setOf("feat", "ft", "featuring", "with", "and", "duet", "vs", "x")

@Serializable
data class SongRef(
    val videoId: String,
    val title: String,
    val artist: String,
    val thumbnailUrl: String? = null,
    val durationText: String? = null,
    val albumName: String? = null,
    val explicit: Boolean? = null,
    /** Playlist entry ID on YouTube Music; never copied from [Song.setVideoId]. */
    val setVideoId: String? = null,
    val likedAt: Long = 0,
    val addedAt: Long = 0,
) {
    fun toSong(): Song {
        val fuller = com.sonora.data.model.fullerArtist(artist, LibraryStore.artistLine(videoId))
        return Song(videoId, title, fuller ?: artist, thumbnailUrl, durationText, albumName = albumName, isExplicit = explicit)
    }

    companion object {
        fun of(song: Song) = SongRef(song.videoId, song.title, song.artist, song.thumbnailUrl, song.durationText, song.albumName, song.isExplicit)
    }
}

@Serializable
data class LocalPlaylist(
    val id: String,
    val name: String,
    val songs: List<SongRef> = emptyList(),
    val createdAt: Long = System.currentTimeMillis(),
    val remoteId: String? = null,
    val privacy: PlaylistPrivacy? = null,
    val account: String? = null,
    val spotifyId: String? = null,
    val spotifyRevision: String? = null,
    val coverUrl: String? = null,
) {
    val synced: Boolean get() = remoteId != null || privacy != null
}

@Serializable
data class SavedList(
    val browseId: String,
    val title: String,
    val subtitle: String = "",
    val thumbnailUrl: String? = null,
    val savedAt: Long = System.currentTimeMillis(),
)

@Serializable
internal data class LibraryDocument(
    val liked: List<SongRef> = emptyList(),
    val playlists: List<LocalPlaylist> = emptyList(),
    val disliked: Set<String> = emptySet(),
    val savedLists: List<SavedList> = emptyList(),
    val hiddenSongs: List<HiddenSong> = emptyList(),
    val hiddenArtists: List<HiddenArtist> = emptyList(),
    val smartPlaylists: List<SmartPlaylist> = emptyList(),
    val artistLines: Map<String, String> = emptyMap(),
    val likedSyncOwner: String? = null,
    val likedSyncedIds: Set<String> = emptySet(),
)

/** Local store for likes, playlists, hidden items, smart playlists, and artist-credit healing. */
object LibraryStore {
    private val json = Json { ignoreUnknownKeys = true }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val doc = MutableStateFlow(LibraryDocument())

    private val _liked = MutableStateFlow<List<SongRef>>(emptyList())
    val liked: StateFlow<List<SongRef>> = _liked.asStateFlow()

    private val _ready = MutableStateFlow(false)
    val ready: StateFlow<Boolean> = _ready.asStateFlow()

    private val _playlists = MutableStateFlow<List<LocalPlaylist>>(emptyList())
    val playlists: StateFlow<List<LocalPlaylist>> = _playlists.asStateFlow()

    private val _savedLists = MutableStateFlow<List<SavedList>>(emptyList())
    val savedLists: StateFlow<List<SavedList>> = _savedLists.asStateFlow()

    private val _disliked = MutableStateFlow<Set<String>>(emptySet())
    val disliked: StateFlow<Set<String>> = _disliked.asStateFlow()

    private val _smart = MutableStateFlow<List<SmartPlaylist>>(emptyList())
    val smartPlaylists: StateFlow<List<SmartPlaylist>> = _smart.asStateFlow()

    fun smartPlaylist(id: String): SmartPlaylist? = _smart.value.firstOrNull { it.id == id }

    fun createSmartPlaylist(name: String, rules: SmartRules): String {
        val id = UUID.randomUUID().toString()
        update { d -> d.copy(smartPlaylists = listOf(SmartPlaylist(id, name.trim().ifEmpty { "Smart playlist" }, rules)) + d.smartPlaylists) }
        return id
    }

    fun updateSmartPlaylist(id: String, name: String, rules: SmartRules) = update { d ->
        d.copy(smartPlaylists = d.smartPlaylists.map { if (it.id == id) it.copy(name = name.trim().ifEmpty { it.name }, rules = rules) else it })
    }

    fun deleteSmartPlaylist(id: String) = update { d -> d.copy(smartPlaylists = d.smartPlaylists.filterNot { it.id == id }) }

    private val _hidden = MutableStateFlow(HiddenList.EMPTY)
    val hidden: StateFlow<HiddenList> = _hidden.asStateFlow()

    fun hideSong(song: Song): HiddenSong {
        val entry = HiddenSong(song.videoId, song.title, song.artist, song.thumbnailUrl, System.currentTimeMillis())
        update { d -> d.copy(hiddenSongs = listOf(entry) + d.hiddenSongs.filterNot { it.videoId == song.videoId }) }
        return entry
    }

    fun unhideSong(videoId: String) = update { d -> d.copy(hiddenSongs = d.hiddenSongs.filterNot { it.videoId == videoId }) }

    fun hideArtist(song: Song): HiddenArtist? {
        val name = HiddenList.mainArtist(song.artist).takeIf { it.isNotBlank() } ?: return null
        val entry = HiddenArtist(name, song.artistId, System.currentTimeMillis())
        update { d -> d.copy(hiddenArtists = listOf(entry) + d.hiddenArtists.filterNot { it.key == entry.key }) }
        return entry
    }

    fun unhideArtist(key: String) = update { d -> d.copy(hiddenArtists = d.hiddenArtists.filterNot { it.key == key }) }

    fun isSaved(browseId: String): Boolean = _savedLists.value.any { it.browseId == browseId }

    fun setSaved(list: SavedList, saved: Boolean) = update { d ->
        val rest = d.savedLists.filterNot { it.browseId == list.browseId }
        d.copy(savedLists = if (saved) listOf(list.copy(savedAt = System.currentTimeMillis())) + rest else rest)
    }

    private var saved: com.sonora.data.SavedFile? = null
    @Volatile private var projectLibraryEnabled = false
    private var projectionPrefs: android.content.SharedPreferences? = null

    @OptIn(FlowPreview::class)
    fun init(context: Context) {
        val f = com.sonora.data.SavedFile(File(context.filesDir, "library.json"), "LibraryStore").also { saved = it }
        // Never overwrite an unreadable library file with an empty snapshot.
        synchronized(credited) { credited.clear() }
        val existed = f.file.exists()
        val loaded = f.read<LibraryDocument?>(null) { json.decodeFromString(LibraryDocument.serializer(), it) }
        val prefs = context.getSharedPreferences("library_projection", Context.MODE_PRIVATE)
        projectionPrefs = prefs
        val damaged = loaded == null && (existed || f.file.parentFile?.listFiles()?.any { it.name.startsWith("library.json.broken-") } == true)
        if (damaged) prefs.edit().putBoolean("paused_after_read_failure", true).apply()
        projectLibraryEnabled = !damaged && !prefs.getBoolean("paused_after_read_failure", false)
        publish((loaded ?: LibraryDocument()).withoutSingleNameLines())
        if (loaded != null) projectLibrary(doc.value)
        _ready.value = true
        scope.launch {
            doc.drop(1).onEach { f.dirty = true }.debounce(800).collect { d ->
                runCatching { f.write(json.encodeToString(LibraryDocument.serializer(), d)); projectLibrary(d) }
                    .onFailure { Log.w("LibraryStore", "Couldn't save the library", it) }
            }
        }
    }

    private fun projectLibrary(d: LibraryDocument) {
        if (!projectLibraryEnabled) return
        com.sonora.core.RustCore.projectLibrary(d.liked, d.playlists.filter { !it.synced && it.spotifyId == null })
    }

    fun flush() { saved?.flushIfDirty { json.encodeToString(LibraryDocument.serializer(), doc.value) } }

    private var pushedLines: Map<String, String> = emptyMap()

    private fun publish(raw: LibraryDocument) {
        val d = healCredits(raw)
        doc.value = d
        _liked.value = d.liked.sortedByDescending { it.likedAt }
        _playlists.value = d.playlists
        _savedLists.value = d.savedLists
        _hidden.value = HiddenList(d.hiddenSongs, d.hiddenArtists)
        _disliked.value = d.disliked
        _smart.value = d.smartPlaylists
        LibraryArtwork.keep(d.liked.map { it.thumbnailUrl } + d.playlists.flatMap { p -> p.songs.map { it.thumbnailUrl } })
        if (d.artistLines != pushedLines) {
            pushedLines = d.artistLines
            com.sonora.data.history.History.applyArtistLines(d.artistLines)
            com.sonora.data.download.Downloads.applyArtistLines(d.artistLines)
        }
    }

    private fun healCredits(d: LibraryDocument): LibraryDocument = synchronized(credited) { healCreditsSince(d, credited) }

    private val credited = HashSet<String>()

    fun artistLine(videoId: String): String? = doc.value.artistLines[videoId]

    fun artistLines(): Map<String, String> = doc.value.artistLines

    fun learnArtistLines(lines: Map<String, String>) {
        if (lines.isEmpty()) return
        if (widestArtistLines(doc.value.artistLines, lines.toList()) == doc.value.artistLines) return
        update { d -> d.copy(artistLines = widestArtistLines(d.artistLines, lines.toList())) }
    }

    @Synchronized
    private fun update(t: (LibraryDocument) -> LibraryDocument) = publish(t(doc.value))

    fun isLiked(videoId: String): Boolean = _liked.value.any { it.videoId == videoId }

    fun isDisliked(videoId: String): Boolean = videoId in doc.value.disliked

    fun dislike(song: Song) {
        update { d -> d.copy(liked = d.liked.filterNot { it.videoId == song.videoId }, disliked = d.disliked + song.videoId) }
        if (AccountStore.signedIn.value && !song.videoId.startsWith("local:")) {
            scope.launch {
                runCatching { Innertube.rate(song.videoId, LikeStatus.DISLIKE) }
                    .onFailure { Log.w("LibraryStore", "Couldn't rate ${song.videoId} down on YouTube Music", it) }
            }
        }
    }

    @Synchronized
    fun addLiked(songs: List<Song>): Int {
        if (songs.isEmpty()) return 0
        var added = 0
        update { d ->
            val have = d.liked.mapTo(HashSet()) { it.videoId }
            val named = SongNames(d.liked)
            val fresh = songs.filter { song ->
                if (song.videoId in have || named.holds(song.title, song.artist)) {
                    false
                } else {
                    named.add(song)
                    true
                }
            }
            if (fresh.isEmpty()) return@update d
            added = fresh.size
            val ids = fresh.mapTo(HashSet()) { it.videoId }
            d.copy(liked = fresh.asReversed().map(SongRef::of) + d.liked, disliked = d.disliked - ids)
        }
        return added
    }

    fun setLiked(song: Song, liked: Boolean) {
        update { d ->
            val rest = d.liked.filterNot { it.videoId == song.videoId }
            d.copy(liked = if (liked) listOf(SongRef.of(song).copy(likedAt = System.currentTimeMillis())) + rest else rest, disliked = if (liked) d.disliked - song.videoId else d.disliked)
        }
        if (AccountStore.signedIn.value && !song.videoId.startsWith("local:")) {
            scope.launch {
                runCatching { Innertube.rate(song.videoId, if (liked) LikeStatus.LIKE else LikeStatus.INDIFFERENT) }
                    .onFailure { Log.w("LibraryStore", "Couldn't rate ${song.videoId} on YouTube Music", it) }
            }
        }
        com.sonora.data.spotify.SpotifyLikes.liked(song, liked)
    }

    @Synchronized
    fun createPlaylist(name: String, first: Song? = null, privacy: PlaylistPrivacy? = null): String {
        val id = UUID.randomUUID().toString()
        val p = LocalPlaylist(id, name.trim().ifEmpty { "New playlist" }, listOfNotNull(first?.let(SongRef::of)), privacy = privacy)
        update { it.copy(playlists = listOf(p) + it.playlists) }
        if (privacy != null) PlaylistSync.enqueue(PlaylistEdit(PlaylistEdit.Kind.CREATE, id))
        return id
    }

    @Synchronized
    fun saveToAccount(id: String, privacy: PlaylistPrivacy) {
        if (playlist(id)?.synced != false) return
        editPlaylist(id) { it.copy(privacy = privacy) }
        PlaylistSync.enqueue(PlaylistEdit(PlaylistEdit.Kind.CREATE, id))
    }

    @Synchronized
    fun addAllToPlaylist(id: String, songs: List<Song>): Int {
        if (playlist(id)?.spotifyId != null) {
            com.sonora.data.Pills.info("Edit this playlist in Spotify")
            return 0
        }
        var added = emptyList<SongRef>()
        editPlaylist(id) { p ->
            val indices = com.sonora.core.RustCore.playlistAppendIndices(p.songs.map { it.videoId }, songs.map { it.videoId })
                ?: error("Native Rust core unavailable for playlistAppendIndices")
            added = indices.map { SongRef.of(songs[it]) }
            p.copy(songs = p.songs + added)
        }
        mirror(id) { remote -> PlaylistEdit(PlaylistEdit.Kind.ADD, id, remote, videoIds = added.map { it.videoId }.filter(::isYouTubeId)) }
        return added.size
    }

    fun addToPlaylist(id: String, song: Song) = addAllToPlaylist(id, listOf(song))

    @Synchronized
    internal fun confirmSpotifyAddition(id: String, spotifyId: String, song: Song) {
        editPlaylist(id) { p ->
            if (p.spotifyId != spotifyId || p.songs.any { it.videoId == song.videoId }) p
            else p.copy(songs = p.songs + SongRef.of(song), spotifyRevision = null)
        }
    }

    @Synchronized
    fun removeFromPlaylist(id: String, index: Int) {
        val gone = playlist(id)?.songs?.getOrNull(index) ?: return
        editPlaylist(id) { p -> p.copy(songs = p.songs.filterIndexed { i, _ -> i != index }) }
        if (!isYouTubeId(gone.videoId)) return
        mirror(id) { remote -> PlaylistEdit(PlaylistEdit.Kind.REMOVE, id, remote, videoIds = listOf(gone.videoId), setVideoId = gone.setVideoId) }
    }

    @Synchronized
    fun removeSongsFromPlaylist(id: String, videoIds: Collection<String>) {
        val p = playlist(id) ?: return
        p.songs.withIndex().filter { it.value.videoId in videoIds }.map { it.index }.sortedDescending().forEach { removeFromPlaylist(id, it) }
    }

    class Removed internal constructor(val playlistId: String, val index: Int, val song: SongRef, internal val token: Long)

    const val UNDO_MS = 8_000L
    private var removals = 0L
    private val waiting = HashMap<Long, kotlinx.coroutines.Job>()

    @Synchronized
    fun removeUndoably(id: String, index: Int): Removed? {
        val gone = playlist(id)?.songs?.getOrNull(index) ?: return null
        editPlaylist(id) { p -> p.copy(songs = p.songs.filterIndexed { i, _ -> i != index }) }
        val removed = Removed(id, index, gone, ++removals)
        if (isYouTubeId(gone.videoId)) {
            waiting[removed.token] = scope.launch {
                kotlinx.coroutines.delay(UNDO_MS)
                synchronized(this@LibraryStore) {
                    if (waiting.remove(removed.token) == null) return@launch
                    mirror(id) { remote -> PlaylistEdit(PlaylistEdit.Kind.REMOVE, id, remote, videoIds = listOf(gone.videoId), setVideoId = gone.setVideoId) }
                }
            }
        }
        return removed
    }

    @Synchronized
    fun undoRemove(removed: Removed) {
        val p = playlist(removed.playlistId) ?: return
        val at = removed.index.coerceIn(0, p.songs.size)
        val songs = p.songs.toMutableList().apply { add(at, removed.song) }
        editPlaylist(removed.playlistId) { it.copy(songs = songs) }
        val held = waiting.remove(removed.token)
        held?.cancel()
        if (held != null || !isYouTubeId(removed.song.videoId)) return
        val id = removed.playlistId
        mirror(id) { remote -> PlaylistEdit(PlaylistEdit.Kind.ADD, id, remote, videoIds = listOf(removed.song.videoId)) }
        val before = songs.drop(at + 1).firstOrNull { isYouTubeId(it.videoId) }?.videoId ?: return
        mirror(id) { remote -> PlaylistEdit(PlaylistEdit.Kind.MOVE, id, remote, videoIds = listOf(removed.song.videoId), before = before) }
    }

    @Synchronized
    fun movePlaylistItem(id: String, from: Int, to: Int) {
        val p = playlist(id) ?: return
        if (from !in p.songs.indices || to !in p.songs.indices || from == to) return
        val songs = p.songs.toMutableList().apply { add(to, removeAt(from)) }
        editPlaylist(id) { it.copy(songs = songs) }
        val moved = songs[to].videoId
        if (!isYouTubeId(moved)) return
        val before = songs.drop(to + 1).firstOrNull { isYouTubeId(it.videoId) }?.videoId
        mirror(id) { remote -> PlaylistEdit(PlaylistEdit.Kind.MOVE, id, remote, videoIds = listOf(moved), before = before) }
    }

    @Synchronized
    fun renamePlaylist(id: String, name: String) {
        val old = playlist(id)?.name ?: return
        val new = name.trim().ifEmpty { old }
        if (new == old) return
        editPlaylist(id) { it.copy(name = new) }
        mirror(id) { remote -> PlaylistEdit(PlaylistEdit.Kind.RENAME, id, remote, name = new) }
    }

    @Synchronized
    fun setPlaylistPrivacy(id: String, privacy: PlaylistPrivacy) {
        val p = playlist(id)?.takeIf { it.synced } ?: return
        if (p.privacy == privacy) return
        editPlaylist(id) { it.copy(privacy = privacy) }
        mirror(id) { remote -> PlaylistEdit(PlaylistEdit.Kind.PRIVACY, id, remote, privacy = privacy) }
    }

    @Synchronized
    fun deletePlaylist(id: String, alsoOnAccount: Boolean = false) {
        val p = playlist(id)
        update { d -> d.copy(playlists = d.playlists.filterNot { it.id == id }) }
        if (p != null && p.synced && (alsoOnAccount || p.remoteId == null)) {
            PlaylistSync.enqueue(PlaylistEdit(PlaylistEdit.Kind.DELETE, id, p.remoteId))
        }
    }

    fun playlist(id: String): LocalPlaylist? = _playlists.value.firstOrNull { it.id == id }

    fun putSpotifyPlaylist(spotifyId: String, name: String, songs: List<Song>, revision: String?, coverUrl: String?) =
        putSpotifyPlaylistRefs(spotifyId, name, songs.map(SongRef::of), revision, coverUrl)

    fun putSpotifyPlaylistRefs(spotifyId: String, name: String, songs: List<SongRef>, revision: String?, coverUrl: String?) {
        val refs = songs.distinctBy { it.videoId }
        update { d ->
            val existing = d.playlists.firstOrNull { it.spotifyId == spotifyId }
            if (existing == null) {
                val p = LocalPlaylist(UUID.randomUUID().toString(), name, refs, spotifyId = spotifyId, spotifyRevision = revision, coverUrl = coverUrl)
                d.copy(playlists = d.playlists + p)
            } else {
                d.copy(playlists = d.playlists.map {
                    if (it.id == existing.id) it.copy(name = name, songs = refs, spotifyRevision = revision, coverUrl = coverUrl) else it
                })
            }
        }
    }

    fun dropSpotifyPlaylists(keep: Set<String>) = update { d ->
        d.copy(playlists = d.playlists.filter { it.spotifyId == null || it.spotifyId in keep })
    }

    private fun editPlaylist(id: String, t: (LocalPlaylist) -> LocalPlaylist) = update { d ->
        d.copy(playlists = d.playlists.map { if (it.id == id) t(it) else it })
    }

    private fun mirror(id: String, make: (remoteId: String?) -> PlaylistEdit) {
        val p = playlist(id)?.takeIf { it.synced } ?: return
        PlaylistSync.enqueue(make(p.remoteId))
    }

    @Synchronized
    internal fun link(id: String, remoteId: String, account: String?) = editPlaylist(id) { it.copy(remoteId = remoteId, account = account) }

    @Synchronized
    internal fun keepLinksFor(account: String): Set<String> {
        val dropped = HashSet<String>()
        update { d ->
            d.copy(playlists = d.playlists.map { p ->
                when {
                    !p.synced -> p
                    PlaylistMerge.forOtherAccount(p, account) -> {
                        dropped += p.id
                        p.copy(remoteId = null, privacy = null, account = null, songs = p.songs.map { it.copy(setVideoId = null) })
                    }
                    p.account == null -> p.copy(account = account)
                    else -> p
                }
            })
        }
        return dropped
    }

    @Synchronized
    internal fun unlink(id: String) = editPlaylist(id) { if (it.remoteId == null) it.copy(privacy = null) else it }

    @Synchronized
    internal fun rememberEntries(id: String, setVideoIds: Map<String, String>) {
        if (setVideoIds.isEmpty()) return
        val p = playlist(id) ?: return
        if (p.songs.none { s -> setVideoIds[s.videoId]?.let { it != s.setVideoId } == true }) return
        editPlaylist(id) { pl -> pl.copy(songs = pl.songs.map { s -> setVideoIds[s.videoId]?.let { s.copy(setVideoId = it) } ?: s }) }
    }

    @Synchronized
    internal fun applyRemote(id: String, remote: com.sonora.data.RemotePlaylist) {
        if (PlaylistSync.isWaiting(id)) return
        val p = playlist(id)?.takeIf { it.remoteId != null } ?: return
        val merged = PlaylistMerge.pull(p, remote)
        if (merged != p) editPlaylist(id) { merged }
    }

    fun likedSyncState(): Pair<String?, Set<String>> =
        doc.value.let { it.likedSyncOwner to it.likedSyncedIds }

    @Synchronized
    internal fun applyLikedSync(owner: String, startedWith: List<SongRef>, liked: List<SongRef>, agreed: Set<String>) =
        update { d -> d.copy(liked = keepLikedEdits(startedWith, d.liked, liked), likedSyncOwner = owner, likedSyncedIds = agreed) }

    fun exportJson(): JsonElement = json.encodeToJsonElement(LibraryDocument.serializer(), doc.value)

    fun importJson(element: JsonElement) {
        synchronized(credited) { credited.clear() }
        publish(json.decodeFromJsonElement(LibraryDocument.serializer(), element).withoutSingleNameLines())
        projectLibraryEnabled = true
        projectionPrefs?.edit()?.remove("paused_after_read_failure")?.apply()
    }

    private fun LibraryDocument.withoutSingleNameLines(): LibraryDocument =
        artistLines.filterValues { com.sonora.data.model.namesSeveral(it) }
            .let { kept -> if (kept.size == artistLines.size) this else copy(artistLines = kept) }
}

internal fun widestArtistLines(known: Map<String, String>, credits: List<Pair<String, String>>): Map<String, String> {
    var out: MutableMap<String, String>? = null
    for ((id, artist) in credits) {
        val wider = com.sonora.data.model.fullerArtist((out ?: known)[id], artist)
        if (wider != null && wider != (out ?: known)[id] && com.sonora.data.model.namesSeveral(wider)) {
            if (out == null) out = LinkedHashMap(known)
            out[id] = wider
        }
    }
    return out ?: known
}

/** Incrementally learns unseen credits and widens only entries that differ from stored lines. */
internal fun healCreditsSince(d: LibraryDocument, credited: MutableSet<String>): LibraryDocument {
    val refs = d.liked.asSequence() + d.playlists.asSequence().flatMap { it.songs.asSequence() }
    val fresh = refs.filter { credited.add(it.videoId + '\u0000' + it.artist) }.toList()
    val lines = if (fresh.isEmpty()) d.artistLines else widestArtistLines(d.artistLines, fresh.map { it.videoId to it.artist })
    fun heal(r: SongRef) = lines[r.videoId]?.takeIf { it != r.artist }?.let { widenRef(r, lines) } ?: r
    val liked = d.liked.map(::heal)
    val playlists = d.playlists.map { p -> if (p.songs.none { s -> lines[s.videoId]?.let { it != s.artist } == true }) p else p.copy(songs = p.songs.map(::heal)) }
    return if (lines == d.artistLines && liked == d.liked && playlists == d.playlists) d
    else d.copy(liked = liked, playlists = playlists, artistLines = lines)
}

internal fun widenRef(ref: SongRef, lines: Map<String, String>): SongRef {
    val wider = com.sonora.data.model.fullerArtist(ref.artist, lines[ref.videoId])
    return if (wider != null && wider != ref.artist) ref.copy(artist = wider) else ref
}
