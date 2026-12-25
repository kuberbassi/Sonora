package com.sonora.data.subsonic

import android.content.Context
import android.content.SharedPreferences
import com.sonora.core.RustCore
import androidx.core.content.edit
import com.sonora.data.DebugLog as Log
import com.sonora.data.Http
import com.sonora.data.KeystoreSealer
import com.sonora.data.SecretSealer
import com.sonora.data.model.Song
import java.io.IOException
import java.security.MessageDigest
import java.security.SecureRandom
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.longOrNull
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.Request

/**
 * Your own music server, through the (Open)Subsonic API: Navidrome, Gonic,
 * Airsonic, Nextcloud Music, LMS and others. Songs stream untouched
 * (`format=raw`), so FLAC and hi-res files play as they are stored.
 *
 * Sign-in uses the API's token scheme: md5(password + salt) with a random
 * salt. The password itself is never stored; the token and salt are, in
 * keystore-sealed app-private storage left out of backups, since together they let anyone
 * sign in to the server.
 *
 * Server songs are [Song]s whose id starts with [PREFIX]. Their cover is
 * stored as `subsonic://cover/<id>`, carrying no credentials, and turned
 * into a real URL only when an image is loaded ([resolveCover]), so the
 * token never ends up in history, playlists or an exported backup.
 */
object Subsonic {
    const val PREFIX = "subsonic:"
    private const val COVER_PREFIX = "subsonic://cover/"
    private const val TAG = "Subsonic"
    private const val API_VERSION = "1.16.1"
    private const val CLIENT = "Sonora"

    data class Server(val url: String, val user: String, val token: String, val salt: String, val type: String?)

    data class Album(
        val id: String,
        val name: String,
        val artist: String,
        val artistId: String?,
        val cover: String?,
        val songCount: Int,
        val year: Int?,
    )

    data class Artist(val id: String, val name: String, val cover: String?, val albumCount: Int)

    data class Playlist(val id: String, val name: String, val songCount: Int, val cover: String?)

    data class Results(val artists: List<Artist>, val albums: List<Album>, val songs: List<Song>)

    private val json = Json { ignoreUnknownKeys = true }
    private var prefs: SharedPreferences? = null
    private var credentialStore: SubsonicCredentialStore? = null
    private val _server = MutableStateFlow<Server?>(null)
    val server: StateFlow<Server?> = _server.asStateFlow()

    fun init(context: Context, sealer: SecretSealer = KeystoreSealer("sonora.subsonic.session")) {
        val p = context.getSharedPreferences("subsonic", Context.MODE_PRIVATE)
        prefs = p
        val store = SubsonicCredentialStore(p, sealer)
        credentialStore = store
        _server.value = store.load()
        RustCore.syncSubsonicConfig(_server.value)
    }

    fun isSubsonic(id: String) = id.startsWith(PREFIX)

    /**
     * Signs in with [address] (a scheme is optional: https is tried first,
     * then http, for servers on a home network), then remembers the token.
     */
    suspend fun connect(address: String, user: String, password: String): Result<Server> = withContext(Dispatchers.IO) {
        runCatching {
            val salt = randomSalt()
            val token = md5(password + salt)
            val candidates = baseUrls(address)
            require(candidates.isNotEmpty()) { "That doesn't look like a server address" }
            var lastError: Throwable? = null
            for (base in candidates) {
                val trial = Server(base, user.trim(), token, salt, null)
                val pinged = runCatching { call(trial, "ping") }
                pinged.onSuccess { body ->
                    val server = trial.copy(type = body["type"].string())
                    if (credentialStore?.save(server) != true) {
                        throw IOException("Couldn't securely save the server account")
                    }
                    _server.value = server
                    RustCore.syncSubsonicConfig(server)
                    return@runCatching server
                }
                lastError = pinged.exceptionOrNull()
            }
            throw lastError ?: IOException("Couldn't reach the server")
        }
    }

    fun disconnect() {
        prefs?.edit { clear() }
        _server.value = null
        RustCore.syncSubsonicConfig(null)
    }

    suspend fun albums(type: String = "newest", size: Int = 40): List<Album> = withContext(Dispatchers.IO) {
        RustCore.subsonicAlbums(type, size) ?: throw IOException("Could not load Subsonic albums")
    }

    suspend fun album(id: String): Pair<Album, List<Song>> = withContext(Dispatchers.IO) {
        RustCore.subsonicAlbum(id) ?: throw IOException("Could not load Subsonic album $id")
    }

    suspend fun artists(): List<Artist> = withContext(Dispatchers.IO) {
        RustCore.subsonicArtists() ?: throw IOException("Could not load Subsonic artists")
    }

    suspend fun artist(id: String): Pair<Artist, List<Album>> = withContext(Dispatchers.IO) {
        RustCore.subsonicArtist(id) ?: throw IOException("Could not load Subsonic artist $id")
    }

    suspend fun playlists(): List<Playlist> = withContext(Dispatchers.IO) {
        RustCore.subsonicPlaylists() ?: throw IOException("Could not load Subsonic playlists")
    }

    suspend fun playlist(id: String): Pair<Playlist, List<Song>> = withContext(Dispatchers.IO) {
        RustCore.subsonicPlaylist(id) ?: throw IOException("Could not load Subsonic playlist $id")
    }

    suspend fun search(query: String): Results = withContext(Dispatchers.IO) {
        RustCore.subsonicSearch(query) ?: throw IOException("Could not search Subsonic server")
    }

    suspend fun randomSongs(size: Int = 50): List<Song> = withContext(Dispatchers.IO) {
        RustCore.subsonicRandomSongs(size) ?: throw IOException("Could not load random Subsonic songs")
    }

    /** Tells the server a song is playing ([submission] false) or was played. */
    suspend fun scrobble(songId: String, timeMs: Long, submission: Boolean) {
        RustCore.subsonicScrobble(songId, timeMs, submission)
    }

    /** The song's file as stored: no transcoding, so lossless stays lossless. */
    fun streamUrl(songId: String): String? {
        if (_server.value == null) return null
        return RustCore.subsonicStreamUrl(songId)
    }

    /** A credential-free cover address for a [Song.thumbnailUrl]. */
    fun coverRef(coverId: String?): String? = coverId?.takeIf { it.isNotBlank() }?.let { "$COVER_PREFIX$it" }

    fun isCoverRef(url: String?) = url?.startsWith(COVER_PREFIX) == true

    /** The real cover URL for a [coverRef], at [size] pixels, or the input unchanged. */
    fun resolveCover(url: String?, size: Int = 600): String? {
        if (!isCoverRef(url)) return url
        if (_server.value == null) return null
        return RustCore.subsonicResolveCoverUrl(url!!, size)
    }

    /** The configured server's host, the only one covers are fetched from besides YouTube's. */
    fun host(): String? = _server.value?.url?.toHttpUrlOrNull()?.host

    // ---- Requests ---------------------------------------------------------------

    private fun call(s: Server, method: String, vararg params: Pair<String, String>): JsonObject {
        val request = Request.Builder().url(url(s, method, *params)).build()
        Http.client.newCall(request).execute().use { r ->
            if (!r.isSuccessful) throw IOException("The server answered ${r.code}")
            return parse(r.body?.string().orEmpty())
        }
    }

    /** The `subsonic-response` body, or an exception carrying the server's own error. */
    internal fun parse(text: String): JsonObject {
        val root = runCatching { json.parseToJsonElement(text).jsonObject }.getOrNull()
            ?: throw IOException("That isn't a Subsonic server")
        val body = root["subsonic-response"].obj()
        if (body["status"].string() != "ok") {
            val error = body["error"].obj()
            val message = error["message"].string() ?: "Request failed"
            throw IOException(if (error["code"].int() == 40) "Wrong username or password" else message)
        }
        return body
    }

    internal fun url(s: Server, method: String, vararg params: Pair<String, String>): HttpUrl {
        val base = s.url.toHttpUrlOrNull() ?: throw IOException("Bad server address")
        return base.newBuilder()
            .addPathSegment("rest")
            .addPathSegment(method)
            .addQueryParameter("u", s.user)
            .addQueryParameter("t", s.token)
            .addQueryParameter("s", s.salt)
            .addQueryParameter("v", API_VERSION)
            .addQueryParameter("c", CLIENT)
            .addQueryParameter("f", "json")
            .apply { params.forEach { (k, v) -> addQueryParameter(k, v) } }
            .build()
    }

    /** Addresses to try for what was typed: as given, or https then http without a scheme. */
    internal fun baseUrls(address: String): List<String> {
        val trimmed = address.trim().trimEnd('/')
        if (trimmed.isEmpty()) return emptyList()
        val tries = if ("://" in trimmed) listOf(trimmed) else listOf("https://$trimmed", "http://$trimmed")
        return tries.mapNotNull { it.toHttpUrlOrNull()?.toString()?.trimEnd('/') }
    }

    internal fun md5(text: String): String =
        MessageDigest.getInstance("MD5").digest(text.toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it) }

    private fun randomSalt(): String {
        val bytes = ByteArray(12).also { SecureRandom().nextBytes(it) }
        return bytes.joinToString("") { "%02x".format(it) }
    }

    // ---- Mapping ----------------------------------------------------------------

    internal fun song(e: JsonElement): Song {
        val o = e.obj()
        val seconds = o["duration"].long()
        return Song(
            videoId = PREFIX + o["id"].string().orEmpty(),
            title = o["title"].string().orEmpty(),
            artist = o["artist"].string().orEmpty(),
            thumbnailUrl = coverRef(o["coverArt"].string()),
            durationText = seconds?.let { com.sonora.data.model.durationTextOf(it * 1000) },
            albumName = o["album"].string(),
        )
    }

    private fun JsonElement?.obj(): JsonObject = this as? JsonObject ?: JsonObject(emptyMap())
    private fun JsonElement?.string(): String? = (this as? JsonPrimitive)?.contentOrNull
    private fun JsonElement?.int(): Int? = (this as? JsonPrimitive)?.intOrNull
    private fun JsonElement?.long(): Long? = (this as? JsonPrimitive)?.longOrNull

}
