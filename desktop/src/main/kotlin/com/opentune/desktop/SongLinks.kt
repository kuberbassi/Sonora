package com.opentune.desktop

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import com.opentune.data.AlbumMatch
import com.opentune.data.isYouTubeId
import com.opentune.data.innertube.Innertube
import com.opentune.data.innertube.InnertubeParser
import com.opentune.data.model.BrowseType
import com.opentune.data.model.SearchFilter
import com.opentune.data.model.SearchResult
import com.opentune.data.model.ShelfItem
import com.opentune.data.model.Song
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * A song's artist and album pages, found as the phone finds them (MusicRepository's
 * artistIdFor and albumIdFor): the song's own ids when it has them, else what YouTube Music's
 * watch data links it to, else a search for the same song or artist. Most songs the desktop
 * plays from history, the queue or a video have no ids of their own, so their names led
 * nowhere when clicked.
 */
internal object SongLinks {
    private val artists = java.util.concurrent.ConcurrentHashMap<String, String>()
    private val albums = java.util.concurrent.ConcurrentHashMap<String, String>()

    private fun firstArtist(song: Song) = splitArtists(song.artist).firstOrNull().orEmpty()

    suspend fun artistId(song: Song, name: String = firstArtist(song)): String? {
        val wanted = name.trim()
        if (wanted.equals(firstArtist(song), ignoreCase = true)) song.artistId?.takeIf { it.startsWith("UC") }?.let { return it }
        val key = "${song.videoId}|${wanted.lowercase()}"
        artists[key]?.let { return it }
        val found = withContext(Dispatchers.IO) {
            if (isYouTubeId(song.videoId)) safely {
                InnertubeParser.watchArtistLinks(Innertube.next(song.videoId), song.videoId)[wanted.lowercase()]
            }?.let { return@withContext it }
            repeat(2) {
                safely {
                    val rows = InnertubeParser.parseSearchPage(Innertube.search(wanted, SearchFilter.ARTISTS.params)).rows
                        .mapNotNull { (it as? SearchResult.Browse)?.item?.takeIf { b -> b.type == BrowseType.ARTIST } }
                    (rows.firstOrNull { it.title.equals(wanted, ignoreCase = true) } ?: rows.firstOrNull())?.browseId
                }?.let { return@withContext it }
            }
            null
        }
        if (found != null) artists[key] = found
        return found
    }

    suspend fun albumId(song: Song): String? {
        song.albumId?.let { return it }
        albums[song.videoId]?.let { return it }
        val found = withContext(Dispatchers.IO) {
            if (isYouTubeId(song.videoId)) safely {
                InnertubeParser.parseWatchQueue(Innertube.next(song.videoId), allVersions = true).firstOrNull { it.videoId == song.videoId }?.albumId
            }?.let { return@withContext it }
            val first = firstArtist(song)
            safely {
                val tracks = InnertubeParser.parseSearchPage(Innertube.search("${AlbumMatch.bareTitle(song.title)} $first", SearchFilter.SONGS.params)).rows
                    .mapNotNull { (it as? SearchResult.Track)?.song ?: (it as? SearchResult.TopTrack)?.song }
                // Only the same recording, or the same title by one of the same artists.
                (tracks.firstOrNull { it.videoId == song.videoId }
                    ?: tracks.firstOrNull { it.albumId != null && AlbumMatch.sameTitle(it.title, song.title) && AlbumMatch.sharesArtist(it.artist, song.artist) })?.albumId
            }?.let { return@withContext it }
            // `Song (From "Film")`: the film's soundtrack, by a name in common.
            AlbumMatch.fromTitle(song.title)?.let { from ->
                safely {
                    InnertubeParser.parseSearchPage(Innertube.search("$from $first", SearchFilter.ALBUMS.params)).rows
                        .mapNotNull { (it as? SearchResult.Browse)?.item?.takeIf { i -> i.type == BrowseType.ALBUM } }
                        .firstOrNull { AlbumMatch.sameTitle(it.title, from) && AlbumMatch.sharesArtist(it.subtitle, song.artist) }?.browseId
                }
            }
        }
        if (found != null) albums[song.videoId] = found
        return found
    }

    private inline fun <T> safely(block: () -> T?): T? = try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (_: Exception) {
        null
    }
}

internal data class ArtistSegment(val name: String, val separatorAfter: String)

private val ARTIST_SPLIT_REGEX = Regex(",\\s+|\\s+&\\s+")

/** Splits an artist attribution string while keeping exact delimiters so each artist can be linked inline. */
internal fun splitArtistSegments(artist: String): List<ArtistSegment> {
    if (artist.isBlank()) return emptyList()
    val result = mutableListOf<ArtistSegment>()
    var cursor = 0
    for (m in ARTIST_SPLIT_REGEX.findAll(artist)) {
        val part = artist.substring(cursor, m.range.first).trim()
        if (part.isNotEmpty()) result += ArtistSegment(part, m.value)
        cursor = m.range.last + 1
    }
    val tail = artist.substring(cursor).trim()
    if (tail.isNotEmpty()) result += ArtistSegment(tail, "")
    else if (result.isNotEmpty()) result[result.lastIndex] = result.last().copy(separatorAfter = "")
    return result
}

/** Returns distinct trimmed artist names from a track's attribution string. */
internal fun splitArtists(artist: String): List<String> =
    splitArtistSegments(artist).map { it.name }.distinct()

/** Opens [song]'s artist page ([name] among several), finding it first if the song doesn't say. */
@Composable
internal fun rememberOpenArtist(): (Song, String?) -> Unit {
    val open = LocalOpen.current
    val scope = rememberCoroutineScope()
    return { song, name ->
        val who = name ?: splitArtists(song.artist).firstOrNull().orEmpty()
        if (who.isNotBlank()) {
            scope.launch {
                val id = if (name == null) SongLinks.artistId(song) else SongLinks.artistId(song, name)
                if (id != null) open(ShelfItem(who, "Artist", null, null, id)) else Notice.show("Couldn't find $who's page")
            }
        }
    }
}

/** Renders [song]'s artists as inline clickable links that open their artist page on click. */
@Composable
internal fun ArtistLinks(
    song: Song,
    style: TextStyle,
    color: Color,
    hoverColor: Color = color,
    prefix: String = "",
    suffix: String = "",
    enabled: Boolean = true,
    fallback: String = "",
    maxLines: Int = 1,
    overflow: TextOverflow = TextOverflow.Ellipsis,
    onArtistClick: ((Song, String) -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val segments = remember(song.artist) { splitArtistSegments(song.artist) }
    val resolvedStyle = if (style.textDirection == TextDirection.Unspecified) style.copy(textDirection = TextDirection.Content) else style
    if (!enabled || segments.isEmpty()) {
        androidx.compose.material3.Text(
            text = prefix + song.artist.ifBlank { fallback } + suffix,
            style = resolvedStyle,
            color = color,
            maxLines = maxLines,
            overflow = overflow,
            modifier = modifier,
        )
        return
    }
    val defaultOpenArtist = rememberOpenArtist()
    val clickArtist = onArtistClick ?: defaultOpenArtist
    val linkStyle = remember(color, hoverColor) {
        TextLinkStyles(
            style = SpanStyle(color = color),
            hoveredStyle = SpanStyle(color = hoverColor, textDecoration = TextDecoration.Underline),
        )
    }
    val text = remember(segments, song.videoId, song.artistId, prefix, suffix, color, linkStyle, clickArtist) {
        buildAnnotatedString {
            if (prefix.isNotEmpty()) {
                withStyle(SpanStyle(color = color)) { append(prefix) }
            }
            segments.forEach { seg ->
                withLink(
                    LinkAnnotation.Clickable(
                        tag = seg.name,
                        styles = linkStyle,
                        linkInteractionListener = { clickArtist(song, seg.name) },
                    ),
                ) {
                    append(seg.name)
                }
                if (seg.separatorAfter.isNotEmpty()) {
                    withStyle(SpanStyle(color = color)) { append(seg.separatorAfter) }
                }
            }
            if (suffix.isNotEmpty()) {
                withStyle(SpanStyle(color = color)) { append(suffix) }
            }
        }
    }
    androidx.compose.material3.Text(
        text = text,
        style = resolvedStyle,
        color = color,
        maxLines = maxLines,
        overflow = overflow,
        modifier = modifier,
    )
}

/** Opens [song]'s album, finding it first if the song doesn't say. */
@Composable
internal fun rememberOpenAlbum(): (Song) -> Unit {
    val open = LocalOpen.current
    val scope = rememberCoroutineScope()
    return { song ->
        scope.launch {
            val id = SongLinks.albumId(song)
            if (id != null) open(ShelfItem(song.albumName ?: song.title, "Album • ${song.artist}", song.thumbnailUrl, null, id))
            else Notice.show("Couldn't find the album for \"${song.title}\"")
        }
    }
}
