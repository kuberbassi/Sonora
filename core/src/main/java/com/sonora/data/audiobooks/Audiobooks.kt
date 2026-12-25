package com.sonora.data.audiobooks

import android.net.Uri
import com.sonora.data.Http
import com.sonora.data.model.Song
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject

/**
 * Free audiobooks: LibriVox's recordings of public-domain books, read by
 * volunteers, as kept by the Internet Archive (some 22,000 of them). A book
 * is one Archive item; each chapter is one of its MP3 files, played straight
 * from the Archive. A chapter's id names the book and the file
 * (`book:<item>/<file>`), so where it plays from never needs storing.
 */
object Audiobooks {
    private const val PREFIX = "book:"
    private const val COLLECTION = "librivoxaudio"
    private const val ARCHIVE = "https://archive.org"

    data class Book(val id: String, val title: String, val author: String, val runtime: String? = null) {
        val coverUrl: String get() = "$ARCHIVE/services/img/$id"
    }

    data class Chapter(val id: String, val number: Int, val title: String, val durationMs: Long)

    data class BookPage(val book: Book, val description: String?, val readers: String?, val chapters: List<Chapter>)

    fun isChapter(id: String) = id.startsWith(PREFIX)

    // ---- Where each book is up to ----------------------------------------------

    /** How far into a book: the chapter, the place in it, and the book's name for the shelf. */
    @Serializable
    data class Progress(val bookId: String, val chapterId: String, val positionMs: Long, val updatedAt: Long, val title: String, val author: String)

    private var prefs: android.content.SharedPreferences? = null
    private val _progress = kotlinx.coroutines.flow.MutableStateFlow<Map<String, Progress>>(emptyMap())
    val progress: kotlinx.coroutines.flow.StateFlow<Map<String, Progress>> = _progress

    fun init(context: android.content.Context) {
        val p = context.getSharedPreferences("audiobooks", android.content.Context.MODE_PRIVATE)
        prefs = p
        _progress.value = runCatching {
            val arr = JSONArray(p.getString("progress", "[]"))
            (0 until arr.length()).map { arr.getJSONObject(it) }.associate { o ->
                o.getString("book") to Progress(o.getString("book"), o.getString("chapter"), o.getLong("pos"), o.getLong("at"), o.optString("title"), o.optString("author"))
            }
        }.getOrDefault(emptyMap())
    }

    /** Remembers where [chapterId] is up to, from the player as it plays. */
    fun save(chapterId: String, positionMs: Long, title: String, author: String) {
        val book = bookOf(chapterId)
        val known = _progress.value[book]
        _progress.value = (_progress.value + (book to Progress(book, chapterId, positionMs, System.currentTimeMillis(), known?.title ?: title, known?.author ?: author)))
            .values.sortedByDescending { it.updatedAt }.take(MAX_BOOKS).associateBy { it.bookId }
        val arr = JSONArray()
        _progress.value.values.forEach { p ->
            arr.put(JSONObject().put("book", p.bookId).put("chapter", p.chapterId).put("pos", p.positionMs).put("at", p.updatedAt).put("title", p.title).put("author", p.author))
        }
        prefs?.edit()?.putString("progress", arr.toString())?.apply()
    }

    /** Export playback positions without account credentials or downloaded media. */
    fun exportProgressJson(): JsonElement = Json.encodeToJsonElement(ListSerializer(Progress.serializer()), _progress.value.values.toList())

    private fun decodeProgressJson(element: JsonElement): List<Progress> {
        val entries = Json.decodeFromJsonElement(ListSerializer(Progress.serializer()), element)
        require(entries.size <= MAX_BOOKS && entries.map { it.bookId }.distinct().size == entries.size) { "Invalid audiobook progress" }
        require(entries.all { it.bookId.isNotBlank() && it.chapterId.startsWith(PREFIX) && bookOf(it.chapterId) == it.bookId }) { "Invalid audiobook chapter" }
        return entries
    }

    fun validateProgressJson(element: JsonElement) { decodeProgressJson(element) }

    /** Restore validated positions; a failed write leaves the in-memory list unchanged. */
    fun importProgressJson(element: JsonElement) {
        val entries = decodeProgressJson(element)
        val p = checkNotNull(prefs) { "Audiobooks are not initialized" }
        val arr = JSONArray()
        entries.forEach { entry ->
            arr.put(JSONObject().put("book", entry.bookId).put("chapter", entry.chapterId).put("pos", entry.positionMs).put("at", entry.updatedAt).put("title", entry.title).put("author", entry.author))
        }
        check(p.edit().putString("progress", arr.toString()).commit()) { "Could not save audiobook progress" }
        _progress.value = entries.associateBy { it.bookId }
    }

    /** Where to pick [chapterId] up, when it's the chapter its book was left in. */
    fun resumeAt(chapterId: String): Long? =
        _progress.value[bookOf(chapterId)]?.takeIf { it.chapterId == chapterId && it.positionMs > RESUME_MIN_MS }?.positionMs

    /** Books started, most recent first. */
    fun inProgress(): List<Progress> = _progress.value.values.sortedByDescending { it.updatedAt }

    private const val MAX_BOOKS = 50
    private const val RESUME_MIN_MS = 15_000L

    /** The book a chapter belongs to. */
    fun bookOf(chapterId: String): String = chapterId.removePrefix(PREFIX).substringBefore('/')

    /** Where a chapter plays from. */
    fun urlOf(chapterId: String): String =
        com.sonora.core.RustCore.audiobookChapterUrl(chapterId)
            ?: error("Native Rust core unavailable for Audiobooks.urlOf")

    /** The most listened-to books, a page at a time. */
    suspend fun popular(page: Int = 1): List<Book> = search(null, page)

    /** Books whose title or author matches [query]; with no query, the most popular. */
    suspend fun search(query: String?, page: Int = 1): List<Book> = withContext(Dispatchers.IO) {
        com.sonora.core.RustCore.searchAudiobooks(query, page)
            ?: throw java.io.IOException("Could not load audiobooks from Internet Archive")
    }

    /** A book's details and its chapters, in order. */
    suspend fun book(id: String): BookPage = withContext(Dispatchers.IO) {
        com.sonora.core.RustCore.fetchAudiobook(id)
            ?: throw java.io.IOException("Could not load audiobook $id")
    }

    internal fun chapters(id: String, files: JSONArray): List<Chapter> {
        val all = (0 until files.length()).map { files.getJSONObject(it) }
        // One file per chapter, in the best of the MP3 forms the book has.
        val format = FORMATS.firstOrNull { f -> all.any { it.optString("format") == f } } ?: return emptyList()
        return all.filter { it.optString("format") == format }
            .mapIndexed { i, f ->
                val track = f.optString("track").substringBefore('/').toIntOrNull() ?: (i + 1)
                Chapter(
                    id = "$PREFIX$id/${f.optString("name")}",
                    number = track,
                    title = f.optString("title").ifBlank { "Chapter $track" },
                    durationMs = parseLength(f.optString("length")),
                )
            }
            .sortedWith(compareBy<Chapter> { it.number }.thenBy { it.id })
    }

    /** A chapter as the player takes it: read by the book's author, the book as its album. */
    fun Chapter.toSong(book: Book) = Song(
        videoId = id,
        title = title,
        artist = book.author,
        thumbnailUrl = book.coverUrl,
        durationText = durationMs.takeIf { it > 0 }?.let(::clock),
        albumName = book.title,
    )

    internal fun parseLength(text: String): Long {
        text.toDoubleOrNull()?.let { return (it * 1000).toLong() }
        val parts = text.split(':').mapNotNull { it.toLongOrNull() }
        return when (parts.size) {
            3 -> ((parts[0] * 60 + parts[1]) * 60 + parts[2]) * 1000
            2 -> (parts[0] * 60 + parts[1]) * 1000
            else -> 0
        }
    }

    private fun clock(ms: Long): String = com.sonora.data.model.durationTextOf(ms)

    /** "Austen, Jane (1775-1817)" or "Jane Austen": "Jane Austen". */
    internal fun cleanAuthor(raw: String): String {
        val first = raw.split(';').first().replace(Regex("""\s*\(.*?\)"""), "").trim()
        val parts = first.split(',').map { it.trim() }
        return if (parts.size == 2 && !parts[1].contains(' ')) "${parts[1]} ${parts[0]}" else first.ifEmpty { "LibriVox" }
    }

    /** The MP3 forms an Archive LibriVox item carries, best first. */
    private val FORMATS = listOf("128Kbps MP3", "VBR MP3", "64Kbps MP3")
}
