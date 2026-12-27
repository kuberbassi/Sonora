package com.sonora.data.lastfm

import android.content.Context
import android.content.SharedPreferences
import androidx.core.content.edit
import com.sonora.data.DebugLog as Log
import com.sonora.data.Http
import com.sonora.data.model.Song
import java.io.IOException
import java.security.MessageDigest
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.FormBody
import okhttp3.Request

/** Last.fm browser authentication trades a short-lived token for a private session key
 * using only the free auth.getToken, auth.getSession, track.updateNowPlaying, and
 * track.scrobble endpoints (no password entry or auth.getMobileSession).
 * The build supplies Sonora's application credentials. Existing sessions keep their own
 * signing key pair so an app update never breaks their queued scrobbles.
 */
object LastFm {
    private const val API = "https://ws.audioscrobbler.com/2.0/"
    private const val AUTH_PAGE = "https://www.last.fm/api/auth/"
    private const val TAG = "LastFm"
    private const val MAX_QUEUED = 500
    const val WAITING_APPROVAL_MSG =
        "Waiting for Last.fm approval in your browser. Click Allow access on Last.fm first."

    private val json = Json { ignoreUnknownKeys = true }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val sending = Mutex()
    private var prefs: SharedPreferences? = null

    data class Account(val user: String)
    data class AuthChallenge(val token: String, val authUrl: String)

    private val _account = MutableStateFlow<Account?>(null)
    val account: StateFlow<Account?> = _account.asStateFlow()

    private val _queued = MutableStateFlow(0)
    val queued: StateFlow<Int> = _queued.asStateFlow()

    @Serializable
    private data class Scrobble(val artist: String, val track: String, val album: String? = null, val timestamp: Long, val durationS: Long? = null)

    fun init(context: Context) {
        val p = context.getSharedPreferences("lastfm", Context.MODE_PRIVATE)
        prefs = p
        p.getString(K_USER, null)?.takeIf { p.getString(K_SESSION, null) != null }?.let { _account.value = Account(it) }
        _queued.value = pending().size
    }

    val apiKey: String get() = prefs?.getString(K_KEY, null).orEmpty()
    val secret: String get() = prefs?.getString(K_SECRET, null).orEmpty()

    private val bundledLogin: Boolean get() = com.sonora.core.BuildConfig.LASTFM_API_KEY.isNotBlank() && com.sonora.core.BuildConfig.LASTFM_API_SECRET.isNotBlank()
    private val loginKey: String get() = if (bundledLogin) com.sonora.core.BuildConfig.LASTFM_API_KEY else apiKey
    private val loginSecret: String get() = if (bundledLogin) com.sonora.core.BuildConfig.LASTFM_API_SECRET else secret
    val canSignIn: Boolean get() = loginKey.isNotBlank() && loginSecret.isNotBlank()

    /** Starts browser-based Last.fm sign-in using `auth.getToken` (no password required). */
    suspend fun startAuth(): Result<AuthChallenge> = kotlinx.coroutines.withContext(Dispatchers.IO) {
        try {
            check(canSignIn) { "Last.fm sign-in isn't available in this build yet." }
            val apiKey = loginKey
            val secret = loginSecret
            val challenge = if (com.sonora.core.RustCore.available) {
                when (val res = com.sonora.core.RustCore.lastFmStartAuthResult(apiKey, secret)) {
                    is com.sonora.core.RustCore.ContractResult.Ok -> {
                        val obj = res.data as? JsonObject ?: error("Last.fm did not return an auth token")
                        val token = obj["token"]?.jsonPrimitive?.content?.trim().orEmpty()
                        val authUrl = obj["auth_url"]?.jsonPrimitive?.content?.trim().orEmpty()
                        check(token.isNotEmpty() && isValidAuthUrl(authUrl)) { "Last.fm returned an invalid approval link" }
                        AuthChallenge(token, authUrl)
                    }
                    is com.sonora.core.RustCore.ContractResult.Err -> error(res.error.message)
                }
            } else {
                val response = call(mapOf("method" to "auth.getToken"), apiKey, secret, session = null, post = false)
                val token = response["token"]?.jsonPrimitive?.content?.trim().orEmpty()
                check(token.isNotEmpty()) { "Last.fm did not return an auth token" }
                val authUrl = okhttp3.HttpUrl.Builder()
                    .scheme("https").host("www.last.fm").addPathSegments("api/auth/")
                    .addQueryParameter("api_key", apiKey.trim())
                    .addQueryParameter("token", token)
                    .build().toString()
                check(isValidAuthUrl(authUrl)) { "Last.fm returned an invalid approval link" }
                AuthChallenge(token, authUrl)
            }
            Result.success(challenge)
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            Result.failure(e)
        }
    }

    /** Completes browser-based Last.fm sign-in using `auth.getSession`. */
    suspend fun finishAuth(token: String): Result<String> = kotlinx.coroutines.withContext(Dispatchers.IO) {
        try {
            check(canSignIn) { "Last.fm sign-in isn't available in this build yet." }
            val cleanToken = token.trim()
            check(cleanToken.isNotEmpty()) { "Missing Last.fm sign-in token." }
            val apiKey = loginKey
            val secret = loginSecret
            val (sessionKey, username) = if (com.sonora.core.RustCore.available) {
                when (val res = com.sonora.core.RustCore.lastFmFinishAuthResult(apiKey, secret, cleanToken)) {
                    is com.sonora.core.RustCore.ContractResult.Ok -> {
                        val obj = res.data as? JsonObject ?: error(WAITING_APPROVAL_MSG)
                        val sk = obj["session_key"]?.jsonPrimitive?.content?.trim().orEmpty()
                        check(sk.isNotEmpty()) { WAITING_APPROVAL_MSG }
                        val user = obj["username"]?.jsonPrimitive?.content?.trim().orEmpty().ifEmpty { "Last.fm user" }
                        sk to user
                    }
                    is com.sonora.core.RustCore.ContractResult.Err -> error(res.error.message)
                }
            } else {
                val response = call(
                    mapOf("method" to "auth.getSession", "token" to cleanToken),
                    apiKey, secret, session = null, post = false,
                )
                val session = response["session"]?.jsonObject ?: error(WAITING_APPROVAL_MSG)
                val sk = session["key"]?.jsonPrimitive?.content?.trim().orEmpty()
                check(sk.isNotEmpty()) { WAITING_APPROVAL_MSG }
                val user = session["name"]?.jsonPrimitive?.content?.trim().orEmpty().ifEmpty { "Last.fm user" }
                sk to user
            }
            kotlinx.coroutines.currentCoroutineContext().ensureActive()
            prefs?.edit {
                putString(K_KEY, apiKey)
                putString(K_SECRET, secret)
                putString(K_SESSION, sessionKey)
                putString(K_USER, username)
            }
            _account.value = Account(username)
            flush()
            Result.success(username)
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            Result.failure(e)
        }
    }

    internal fun isValidAuthUrl(url: String): Boolean = url.startsWith(AUTH_PAGE)

    fun isWaitingForApproval(message: String?): Boolean {
        val msg = message.orEmpty().lowercase()
        return "waiting for last.fm" in msg || "not been authorized" in msg
    }

    /**
     * This phone's sign-in, for another of the person's devices the person chose to sign in
     * too (sealed end to end by the pairing). A session key works only with the application
     * key that made it, so that key goes with it. Its secret goes only when it's the person's
     * own application: Sonora's is in every Sonora build already and never needs to travel.
     */
    fun shared(): com.sonora.data.account.PairingExtras.LastFm? {
        val p = prefs ?: return null
        val session = p.getString(K_SESSION, null) ?: return null
        val user = p.getString(K_USER, null) ?: return null
        val key = apiKey.takeIf { it.isNotBlank() } ?: return null
        val own = key != com.sonora.core.BuildConfig.LASTFM_API_KEY
        return com.sonora.data.account.PairingExtras.LastFm(session, user, key, secret.takeIf { own && it.isNotBlank() })
    }

    fun signOut() {
        prefs?.edit {
            remove(K_SESSION)
            remove(K_USER)
            remove(K_QUEUE)
        }
        _account.value = null
        _queued.value = 0
    }

    /** "Now playing" on the listener's profile; nothing is queued if it fails. */
    fun nowPlaying(song: Song, durationMs: Long) {
        val session = prefs?.getString(K_SESSION, null) ?: return
        if (song.artist.isBlank()) return
        scope.launch {
            runCatching {
                if (com.sonora.core.RustCore.available) {
                    val trackJson = com.sonora.core.RustCore.trackJson(song, durationMs)
                    val ok = com.sonora.core.RustCore.lastFmNowPlaying(
                        apiKey = apiKey,
                        secret = secret,
                        sessionKey = session,
                        trackJson = trackJson,
                        durationS = (durationMs / 1000).takeIf { it > 0 },
                    )
                    if (!ok) throw IOException("Last.fm now playing rejected by RustCore")
                } else {
                    call(
                        buildMap {
                            put("method", "track.updateNowPlaying")
                            put("artist", primaryArtist(song.artist))
                            put("track", song.title)
                            song.albumName?.let { put("album", it) }
                            if (durationMs > 0) put("duration", (durationMs / 1000).toString())
                        },
                        apiKey, secret, session,
                    )
                }
            }.onFailure { Log.w(TAG, "now playing failed", it) }
        }
    }

    /** Records a listen that started at [startedAtMs] (wall clock), then sends everything waiting. */
    fun scrobble(song: Song, startedAtMs: Long, durationMs: Long) {
        if (prefs?.getString(K_SESSION, null) == null || song.artist.isBlank()) return
        val item = Scrobble(primaryArtist(song.artist), song.title, song.albumName, startedAtMs / 1000, (durationMs / 1000).takeIf { it > 0 })
        savePending((pending() + item).takeLast(MAX_QUEUED))
        flush()
    }

    private fun flush() {
        scope.launch {
            sending.withLock {
                val session = prefs?.getString(K_SESSION, null) ?: return@withLock
                // Last.fm takes up to 50 scrobbles in one request.
                while (true) {
                    val batch = pending().take(50)
                    if (batch.isEmpty()) break
                    val ok = if (com.sonora.core.RustCore.available) {
                        var sent = 0
                        for (s in batch) {
                            val track = com.sonora.core.RustCore.trackJson(
                                Song("", s.track, s.artist, null, albumName = s.album),
                                (s.durationS ?: 0L) * 1000L,
                            )
                            val oneOk = com.sonora.core.RustCore.lastFmScrobble(
                                apiKey = apiKey,
                                secret = secret,
                                sessionKey = session,
                                trackJson = track,
                                timestampS = s.timestamp,
                                durationS = s.durationS,
                            )
                            if (!oneOk) break
                            sent += 1
                        }
                        if (sent > 0) savePending(pending().drop(sent))
                        sent == batch.size
                    } else {
                        val params = mutableMapOf("method" to "track.scrobble")
                        batch.forEachIndexed { i, s ->
                            params["artist[$i]"] = s.artist
                            params["track[$i]"] = s.track
                            params["timestamp[$i]"] = s.timestamp.toString()
                            s.album?.let { params["album[$i]"] = it }
                            s.durationS?.let { params["duration[$i]"] = it.toString() }
                        }
                        val sentBatch = runCatching { call(params, apiKey, secret, session) }
                            .onFailure { Log.w(TAG, "scrobble failed; ${batch.size} kept for later", it) }
                            .getOrNull()
                            ?.let { it["scrobbles"] != null }
                            ?: false
                        if (sentBatch) savePending(pending().drop(batch.size))
                        sentBatch
                    }
                    if (!ok) break
                }
            }
        }
    }

    /** A song's write-up on Last.fm: its listeners' wiki summary, and the page it's from. */
    data class Wiki(val text: String, val url: String)

    /**
     * Disabled so free Last.fm API keys strictly stay on the 4 exempt endpoints
     * (`auth.getToken`, `auth.getSession`, `track.updateNowPlaying`, `track.scrobble`).
     * Last.fm's Dec 1, 2026 policy gates `track.getInfo` behind Pro keys; Wikipedia
     * continues to supply song write-ups in [com.sonora.ui.player.SongInfo].
     */
    @Suppress("UNUSED_PARAMETER")
    suspend fun trackWiki(artist: String, title: String): Wiki? = null

    /** The wiki summary in a track.getInfo answer, as plain text without Last.fm's own "Read more" link. */
    internal fun parseWiki(body: String): Wiki? {
        val track = runCatching { json.parseToJsonElement(body).jsonObject["track"]?.jsonObject }.getOrNull() ?: return null
        val wiki = track["wiki"] as? JsonObject ?: return null
        val summary = (wiki["summary"] as? kotlinx.serialization.json.JsonPrimitive)?.content.orEmpty()
        val text = summary
            .replace(Regex("""<a\s[^>]*>\s*Read more on Last\.fm\s*</a>\.?""", RegexOption.IGNORE_CASE), "")
            .replace(Regex("<[^>]+>"), "")
            .replace("&quot;", "\"").replace("&amp;", "&").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">")
            .trim()
        if (text.length < 40) return null
        val page = (track["url"] as? kotlinx.serialization.json.JsonPrimitive)?.content
            ?.takeIf { it.startsWith("https://www.last.fm/") } ?: return null
        return Wiki(text, page)
    }

    /** The first of "A, B & C": Last.fm matches better on the main artist. */
    private fun primaryArtist(artist: String): String =
        artist.split(", ", " & ", " x ", " feat. ", " ft. ").first().trim().ifEmpty { artist }

    private fun pending(): List<Scrobble> =
        prefs?.getString(K_QUEUE, null)?.let { runCatching { json.decodeFromString(ListSerializer(Scrobble.serializer()), it) }.getOrNull() }.orEmpty()

    private fun savePending(list: List<Scrobble>) {
        prefs?.edit { putString(K_QUEUE, json.encodeToString(ListSerializer(Scrobble.serializer()), list)) }
        _queued.value = list.size
    }

    /** A signed Last.fm request: md5 of the sorted parameters and the secret. */
    private fun call(
        params: Map<String, String>,
        apiKey: String,
        secret: String,
        session: String?,
        post: Boolean = true,
    ): JsonObject {
        val all = buildMap {
            putAll(params)
            put("api_key", apiKey.trim())
            session?.let { put("sk", it) }
        }
        val signature = md5(all.toSortedMap().entries.joinToString("") { it.key + it.value } + secret.trim())
        val request = if (post) {
            val body = FormBody.Builder().apply {
                all.forEach { (k, v) -> add(k, v) }
                add("api_sig", signature)
                add("format", "json")
            }.build()
            Request.Builder().url(API).post(body).build()
        } else {
            val url = okhttp3.HttpUrl.Builder().scheme("https").host("ws.audioscrobbler.com")
                .addPathSegment("2.0").addPathSegment("").apply {
                    all.forEach { (k, v) -> addQueryParameter(k, v) }
                    addQueryParameter("api_sig", signature)
                    addQueryParameter("format", "json")
                }.build()
            Request.Builder().url(url).get().build()
        }
        Http.client.newCall(request).execute().use { r ->
            val text = r.body?.string().orEmpty()
            val obj = runCatching { json.parseToJsonElement(text).jsonObject }.getOrNull()
                ?: throw IOException("Last.fm answered ${r.code}")
            if (obj["error"] != null) {
                val code = obj["error"]?.jsonPrimitive?.content
                val msg = errorOf(obj)
                if (code == "14" || isWaitingForApproval(msg)) throw IOException(WAITING_APPROVAL_MSG)
                throw IOException(msg ?: "Last.fm refused the request")
            }
            return obj
        }
    }

    private fun errorOf(obj: JsonObject): String? = obj["message"]?.jsonPrimitive?.content

    private fun md5(text: String): String =
        MessageDigest.getInstance("MD5").digest(text.toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it) }

    private const val K_KEY = "api_key"
    private const val K_SECRET = "secret"
    private const val K_SESSION = "session"
    private const val K_USER = "user"
    private const val K_QUEUE = "queue"
}
