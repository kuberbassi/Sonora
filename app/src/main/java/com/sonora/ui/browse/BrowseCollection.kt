package com.sonora.ui.browse

import com.sonora.ui.theme.AppShapes
import androidx.compose.foundation.shape.CircleShape

import com.sonora.ui.components.tipAnchor
import com.sonora.ui.pageBleed
import com.sonora.ui.pageBox
import com.sonora.ui.components.pinnedToTop
import com.sonora.ui.components.iconRes
import com.sonora.ui.components.meaning
import com.sonora.ui.components.GlassPage
import com.sonora.ui.components.LocalHazeState
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.draw.drawBehind
import dev.chrisbanes.haze.HazeProgressive
import dev.chrisbanes.haze.HazeTint
import dev.chrisbanes.haze.hazeEffect

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import kotlinx.coroutines.launch
import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.clickable
import androidx.compose.ui.focus.focusRequester
import com.sonora.data.model.durationMillis
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import com.sonora.ui.theme.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import com.sonora.ui.theme.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.border
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import kotlin.math.roundToInt
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sonora.data.MusicRepository
import com.sonora.data.model.BrowseType
import com.sonora.data.model.HEADER_ART_PX
import com.sonora.data.model.CARD_ART_PX
import com.sonora.data.model.Song
import com.sonora.data.model.UiState
import com.sonora.data.model.artworkAt
import com.sonora.ui.components.Artwork
import com.sonora.ui.components.GlassBackButton
import com.sonora.ui.components.glass
import com.sonora.ui.components.posterLayout
import com.sonora.ui.components.PosterCaps
import com.sonora.ui.components.HeaderButtonsScope
import com.sonora.ui.components.pageButtonFace
import com.sonora.ui.components.pageButtonInk
import com.sonora.ui.components.recordHeaderPicture
import com.sonora.ui.components.recordPageBackdrop
import com.sonora.ui.components.rememberHeaderBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import com.sonora.ui.components.PosterPill
import com.sonora.ui.components.PosterRound
import com.sonora.ui.components.POSTER_ROUND
import com.sonora.ui.components.ErrorState
import com.sonora.ui.components.Placeholder
import com.sonora.ui.components.SongListItem
import com.sonora.ui.components.SongRowPlaceholder
import com.sonora.ui.rememberLoader
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons

/**
 * A full-width square for the complete cover. Wide artwork is fitted within it;
 * the title follows below, and a light edge scrim keeps the top controls readable.
 * [cover] supplies generated artwork when a playlist has no image URL.
 */
@Composable
internal fun FullListCover(url: String?, modifier: Modifier = Modifier, cover: (@Composable () -> Unit)? = null) {
    Box(modifier.fillMaxWidth().aspectRatio(1f).clipToBounds()) {
        if (cover != null) cover()
        else Artwork(url, Modifier.matchParentSize(), shape = androidx.compose.ui.graphics.RectangleShape,
            placeholder = ImageVector.vectorResource(AppIcons.Album), contentScale = androidx.compose.ui.layout.ContentScale.Fit,
            containerColor = Color.Transparent)
        Box(Modifier.matchParentSize().background(Brush.verticalGradient(
            0f to Color.Black.copy(alpha = 0.25f), 0.16f to Color.Transparent,
            0.92f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.12f))))
    }
}

/** The title starts below the complete square cover, never over the artwork. */
internal const val FULL_COVER_TITLE_AT = 1f
private const val COLLECTION_HERO_FRACTION = 0.68f

/** The least height the full-cover hero may take: its title, counts and buttons need that much room. */
private val COLLECTION_HERO_MIN_HEIGHT = 340.dp

/**
 * The full-cover hero's height: its share of the screen, floored at
 * [COLLECTION_HERO_MIN_HEIGHT]. Sideways the screen's height halves while
 * the hero's contents keep theirs, so the share alone would crush them.
 * Every list page's scroll threshold reads the height from here too, so
 * the hero and its thresholds can never drift apart. A hero with its own
 * share of the screen (the artist page's photo) passes it and floors at
 * the same minimum.
 */
@Composable
internal fun collectionHeroHeight(fraction: Float = COLLECTION_HERO_FRACTION): androidx.compose.ui.unit.Dp {
    val share = maxOf(
        (androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp * fraction).dp,
        COLLECTION_HERO_MIN_HEIGHT,
    )
    // A large screen's share of its height is a wall of cover: kept to a hero's size there.
    return if (com.sonora.ui.currentPageSpread() == com.sonora.ui.PageSpread.PHONE) share else minOf(share, COLLECTION_HERO_MAX_LARGE)
}

/** The tallest the full-cover hero gets on a large screen. */
private val COLLECTION_HERO_MAX_LARGE = 480.dp
internal const val LIST_PARALLAX = 0.4f
private const val COLLECTION_PAGE_SIZE = 50

/** Shared artwork, typography and spacing for YouTube, Spotify and local playlists. */
@Composable
internal fun PlaylistHeading(title: String, subtitle: String, thumbnail: String?, songs: List<com.sonora.data.model.Song>,
                             isAlbum: Boolean = false, cover: (@Composable () -> Unit)? = null,
                             /** False when the cover is shown across the page above ([FullListCover]). */
                             showCover: Boolean = true) {
    val coverSize = Modifier.fillMaxWidth(0.76f).aspectRatio(1f)
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        if (!showCover) Unit
        else if (cover == null) Artwork(
            thumbnail.artworkAt(HEADER_ART_PX),
            coverSize.shadow(24.dp, MaterialTheme.shapes.large),
            shape = MaterialTheme.shapes.large,
            placeholder = ImageVector.vectorResource(AppIcons.Album),
        )
        else Box(coverSize.shadow(24.dp, MaterialTheme.shapes.large)) { cover() }
        Text(
            title,
            style = if (showCover) MaterialTheme.typography.headlineSmall else MaterialTheme.typography.headlineMedium,
            fontWeight = androidx.compose.ui.text.font.FontWeight.Bold,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = if (showCover) 20.dp else 0.dp),
        )
        // Who it's by, then what it is: "Playlist · 146 Tracks · 9h 48m".
        if (subtitle.isNotBlank()) {
            com.sonora.ui.components.SubtitleLine(
                subtitle,
                explicit = isAlbum && songs.any { it.isExplicit == true },
                style = MaterialTheme.typography.titleMedium,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(top = 4.dp),
            )
        }
        Text(
            listMeta(if (isAlbum) "Album" else "Playlist", songs),
            style = MaterialTheme.typography.labelLarge,
            fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(top = 6.dp),
        )
    }
}

/** Shuffle in a round glass button, Play as a wide light pill, and a round button to save the list. */
@Composable
internal fun ListPlayRow(
    enabled: Boolean,
    saved: Boolean,
    onPlay: () -> Unit,
    onShuffle: () -> Unit,
    onSmartShuffle: () -> Unit,
    onSave: (() -> Unit)?,
    modifier: Modifier = Modifier,
    actionLabel: String? = null,
    /** The queue playing now is this list's and it is playing: offer Pause instead of Play. */
    showPause: Boolean = false,
    /** Set while the queue playing now is this list's: pressing Play or Pause pauses or resumes it in place, never a restart. */
    onToggle: (() -> Unit)? = null,
    /** This list's queue is still loading: the Play button shows but cannot be pressed again. */
    busy: Boolean = false,
) {
    val colors = MaterialTheme.colorScheme
    if (posterLayout()) {
        // Play as a glass pill, then round glass buttons beside it, centred under the title.
        Row(modifier, horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
            PosterPill(com.sonora.ui.theme.tr(if (showPause) "Pause" else "Play"), ImageVector.vectorResource(if (showPause) AppIcons.Pause else AppIcons.PlayArrow), enabled && !busy, onToggle ?: onPlay)
            ShuffleButton(onShuffle, onSmartShuffle, Modifier.size(POSTER_ROUND), enabled = enabled, compact = true)
            if (onSave != null) PosterRound(
                if (saved) ImageVector.vectorResource(AppIcons.Check) else ImageVector.vectorResource(AppIcons.Add),
                actionLabel ?: if (saved) "Remove from library" else "Save to library",
                enabled = enabled, onClick = onSave,
            )
        }
        return
    }
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        ShuffleButton(onShuffle, onSmartShuffle, Modifier.size(56.dp), enabled = enabled, compact = true)
        androidx.compose.material3.Button(
            onClick = onToggle ?: onPlay,
            enabled = enabled && !busy,
            modifier = Modifier.weight(1f).height(56.dp),
            colors = androidx.compose.material3.ButtonDefaults.buttonColors(containerColor = colors.onSurface, contentColor = colors.surface),
        ) {
            Icon(ImageVector.vectorResource(if (showPause) AppIcons.Pause else AppIcons.PlayArrow), null)
            Spacer(Modifier.width(8.dp))
            Text(com.sonora.ui.theme.tr(if (showPause) "Pause" else "Play"), style = MaterialTheme.typography.titleMedium)
        }
        if (onSave != null) Box(
            Modifier.size(56.dp).pageButtonFace(androidx.compose.foundation.shape.CircleShape, poster = false).clickable(enabled = enabled, onClick = onSave),
            contentAlignment = Alignment.Center,
        ) {
            Icon(if (saved) ImageVector.vectorResource(AppIcons.Check) else ImageVector.vectorResource(AppIcons.Add), actionLabel ?: if (saved) "Remove from library" else "Save to library", tint = pageButtonInk())
        }
    }
}

/** How tall the list search field is. */
internal val SEARCH_FIELD_HEIGHT = 56.dp

/**
 * "Search this list", in a rounded field under the buttons. Its X clears what's typed and shows
 * only while there's something to clear: closing the search is the bar's own X, and with both
 * there were two X buttons that did the same thing.
 */
@Composable
internal fun ListSearchField(query: String, onQuery: (String) -> Unit, onClear: () -> Unit, modifier: Modifier = Modifier, autoFocus: Boolean = false) {
    val colors = MaterialTheme.colorScheme
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(autoFocus) { if (autoFocus) runCatching { focus.requestFocus() } }
    Row(
        modifier.fillMaxWidth().height(SEARCH_FIELD_HEIGHT).clip(AppShapes.large)
            .background(colors.surfaceContainerHigh.copy(alpha = 0.85f)).padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(ImageVector.vectorResource(AppIcons.Search), null, tint = colors.onSurfaceVariant)
        Spacer(Modifier.width(12.dp))
        Box(Modifier.weight(1f)) {
            if (query.isEmpty()) Text(com.sonora.ui.theme.tr("Search this list"), style = MaterialTheme.typography.bodyLarge, color = colors.onSurfaceVariant)
            androidx.compose.foundation.text.BasicTextField(
                query, onQuery,
                singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(color = colors.onSurface),
                cursorBrush = androidx.compose.ui.graphics.SolidColor(colors.primary),
                modifier = Modifier.fillMaxWidth().focusRequester(focus),
            )
        }
        if (query.isNotEmpty()) androidx.compose.material3.IconButton(onClick = onClear) { Icon(ImageVector.vectorResource(AppIcons.Close), "Clear search") }
    }
}

/** Whether a list is saved in the account's library on YouTube Music, and how to take it out. */
internal class AccountSaved(val saved: Boolean, val ask: () -> Unit)

/**
 * A playlist someone else made, saved to the account's library on YouTube Music: shown
 * saved, with a way to remove it, asked first since it goes from the library on every device.
 * Not for the account's own playlists, which are deleted, not removed.
 */
@Composable
internal fun rememberAccountSaved(c: com.sonora.data.Collection, own: Boolean): AccountSaved {
    val context = androidx.compose.ui.platform.LocalContext.current.applicationContext
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val accountLists by com.sonora.data.library.LibraryCache.playlists.collectAsState()
    val signedIn by com.sonora.data.account.AccountStore.signedIn.collectAsState()
    var removed by remember(c.browseId) { mutableStateOf(false) }
    var asking by remember { mutableStateOf(false) }
    var working by remember { mutableStateOf(false) }
    val listed = accountLists.any { it.browseId?.removePrefix("VL") == c.browseId.removePrefix("VL") }
    // Playlists only: removing an album takes an id its page here doesn't carry.
    val saved = signedIn && !own && !removed && listed && c.browseId.startsWith("VL")
    if (asking) com.sonora.ui.components.FloatingDialog(
        onDismissRequest = { if (!working) asking = false },
        title = { Text("Remove from your library?") },
        text = { Text(com.sonora.i18n.Tr.f("{0} comes out of your YouTube Music library on every device. You can save it again later.", c.title)) },
        confirmButton = {
            com.sonora.ui.components.SheetButton(if (working) "Removing…" else "Remove", loading = working, enabled = !working, onClick = {
                working = true
                scope.launch {
                    val ok = com.sonora.data.library.PlaylistSync.removeFromAccountLibrary(c.browseId, c.browseId.removePrefix("VL"))
                    working = false
                    asking = false
                    if (ok) {
                        removed = true
                        com.sonora.data.Pills.done(com.sonora.i18n.Tr.f("Removed {0} from your library", c.title), context)
                    } else {
                        com.sonora.data.Pills.error("Couldn't remove it. Check the connection and try again.", context)
                    }
                }
            })
        },
        dismissButton = { com.sonora.ui.components.SheetButton("Cancel", onClick = { asking = false }, enabled = !working, closes = true) },
    )
    return AccountSaved(saved) { asking = true }
}

/** The page's own menu: the list's cover and name, then what can be done with the whole list. */
@Composable
private fun ListMoreSheet(c: com.sonora.data.Collection, isAlbum: Boolean, actions: SongActions, onRefresh: () -> Unit, onDismiss: () -> Unit) {
    val fromList = com.sonora.ui.library.LocalDownloadList.current
    val context = androidx.compose.ui.platform.LocalContext.current
    val savedLists by com.sonora.data.library.LibraryStore.savedLists.collectAsState()
    val saved = savedLists.any { it.browseId == c.browseId }
    val own = rememberOwnPlaylist(c)
    val accountSaved = rememberAccountSaved(c, own != null)
    // Every song of the album or playlist into a playlist at once, from the same picker as one song.
    var adding by remember { mutableStateOf(false) }
    if (adding) {
        com.sonora.ui.components.AddAllToPlaylistDialog(c.songs, onDismiss = { adding = false; onDismiss() }, onDone = { adding = false; onDismiss() })
        return
    }
    com.sonora.ui.components.FloatingCard(
        onDismiss = onDismiss,
        contentPadding = PaddingValues(0.dp),
        expandable = true,
        startExpanded = true,
        fullFraction = 1f,
        header = {
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                if (com.sonora.ui.library.isYouTubeLikes(c.browseId)) {
                    com.sonora.ui.components.LikedPlaylistCover(Modifier.size(56.dp))
                } else Artwork(c.thumbnailUrl.artworkAt(com.sonora.data.model.ROW_ART_PX), Modifier.size(56.dp))
                Spacer(Modifier.width(14.dp))
                Column(Modifier.weight(1f)) {
                    Text(c.title, style = MaterialTheme.typography.titleMedium, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(c.subtitle, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            com.sonora.ui.components.MenuGroupBreak()
        },
    ) {
        val card = com.sonora.ui.components.LocalFloatingCard.current
        val close: () -> Unit = { card?.close() ?: onDismiss() }
        Column {
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Refresh), "Refresh") { close(); onRefresh() }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.PlaylistPlay), "Play next") { close(); c.songs.asReversed().forEach(actions.playNext) }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.QueueMusic), "Add to queue") { close(); c.songs.forEach(actions.addToQueue) }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Download), "Download all") {
                close()
                com.sonora.data.tips.Tips.done(com.sonora.data.tips.Tip.DOWNLOAD)
                c.songs.forEach { com.sonora.data.download.Downloads.enqueue(context, it) }
                fromList?.keepWhole(c.songs)
                com.sonora.data.Pills.done(com.sonora.i18n.Tr.f("Downloading {0} songs", c.songs.size), context)
            }
            val watches by com.sonora.data.connect.Connect.watches.collectAsState()
            watches.forEach { w ->
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Watch), com.sonora.ui.connect.SendToWatch.label(w, watches)) {
                    close()
                    com.sonora.ui.connect.SendToWatch.collection(context, w, c.browseId, c.title, c.subtitle, c.thumbnailUrl)
                }
            }
            if (c.songs.isNotEmpty()) com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.PlaylistAdd), if (isAlbum) "Add album to playlist" else "Add all to playlist") { adding = true }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Share), "Share") { close(); com.sonora.ui.share.ListShare.shareList(context, c.title, c.browseId, com.sonora.ui.share.ListShare.coversFor(c.thumbnailUrl, c.songs, album = c.browseId.startsWith("MPRE")), c.subtitle) }
            val ownNow = own
            if (ownNow != null) {
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource((ownNow.privacy ?: com.sonora.data.model.PlaylistPrivacy.PRIVATE).iconRes), (ownNow.privacy ?: com.sonora.data.model.PlaylistPrivacy.PRIVATE).meaning) { ownNow.choose() }
            }
            // Already in the account's library (made there or saved there): nothing to add.
            val accountLists by com.sonora.data.library.LibraryCache.playlists.collectAsState()
            val inAccount = own != null || accountSaved.saved || accountLists.any { it.browseId?.removePrefix("VL") == c.browseId.removePrefix("VL") }
            if (saved || !inAccount) {
                com.sonora.ui.components.MenuRow(
                    ImageVector.vectorResource(if (saved) AppIcons.BookmarkRemove else AppIcons.BookmarkAdd),
                    if (saved) "Remove from Library" else "Add to Library",
                ) {
                    close()
                    com.sonora.data.library.LibraryStore.setSaved(com.sonora.data.library.SavedList(c.browseId, c.title, c.subtitle, c.thumbnailUrl), !saved)
                    com.sonora.data.Pills.done(if (saved) "Removed from Library" else "Added to Library", context)
                }
            }
            if (accountSaved.saved) {
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.BookmarkRemove), "Remove from your library") { close(); accountSaved.ask() }
            }
            Spacer(Modifier.height(8.dp))
        }
    }
}

/**
 * A collection's hero, in the library pages' shape: the cover across the
 * whole top, the name and counts over its fade, then the page's actions -
 * the play row and its tools - inside it.
 */
@Composable
internal fun CollectionHero(
    title: String,
    subtitle: String,
    explicit: Boolean,
    meta: String,
    thumbnailUrl: String?,
    fallbackCover: (@Composable () -> Unit)?,
    buttons: @Composable () -> Unit,
    band: com.sonora.ui.components.RubberBandOverscroll? = null,
    listState: androidx.compose.foundation.lazy.LazyListState? = null,
    /** "Album" or "Playlist", leading the Poster layout's counts line. */
    kind: String? = null,
    /** The Poster layout's counts in spaced capitals, as albums and playlists have them; in plain words when false. */
    countsInCaps: Boolean = true,
    /** A line about the list as a whole under its name, before the buttons: a downloaded list's state. */
    status: (@Composable () -> Unit)? = null,
) {
    val poster = posterLayout()
    ListHero(
        cover = { m ->
            when {
                !thumbnailUrl.isNullOrBlank() -> Artwork(thumbnailUrl.artworkAt(com.sonora.data.model.PLAYER_ART_PX), m, shape = androidx.compose.ui.graphics.RectangleShape)
                fallbackCover != null -> Box(m) { fallbackCover() }
                else -> Box(m.background(MaterialTheme.colorScheme.surfaceVariant))
            }
        },
        band = band,
        listState = listState,
    ) {
        Text(title, style = MaterialTheme.typography.displaySmall, fontWeight = androidx.compose.ui.text.font.FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface, textAlign = LocalHeroTextAlign.current, maxLines = 2, overflow = TextOverflow.Ellipsis)
        if (poster) {
            // The title, who it's by in spaced capitals, the buttons, then what it is and how long:
            // "ALBUM · 9 SONGS · 42 MIN", over a hairline where the songs begin.
            if (subtitle.isNotBlank()) PosterCaps(subtitle, Modifier.padding(top = 12.dp), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.86f))
            if (status != null) Box(Modifier.padding(top = 12.dp)) { status() }
            Spacer(Modifier.height(24.dp))
            buttons()
            // "42m" reads "42 MIN" in capitals, as "1h 5m" reads "1 HR 5 MIN".
            val counts = meta.replace(" • ", " · ").replace(Regex("""(\d+)m\b"""), "$1 min").replace(Regex("""(\d+)h\b"""), "$1 hr")
            val line = listOfNotNull(kind?.let { com.sonora.ui.theme.tr(it) }, counts.ifBlank { null }).joinToString(" · ")
            if (countsInCaps) PosterCaps(line, Modifier.padding(top = 22.dp))
            else Text(
                line, style = MaterialTheme.typography.labelLarge.copy(fontFeatureSettings = "tnum"), fontWeight = androidx.compose.ui.text.font.FontWeight.Medium,
                color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = androidx.compose.ui.text.style.TextAlign.Center, maxLines = 1, overflow = TextOverflow.Ellipsis,
                modifier = Modifier.fillMaxWidth().padding(top = 20.dp),
            )
            androidx.compose.material3.HorizontalDivider(Modifier.padding(top = 20.dp, bottom = 6.dp), color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.12f))
            return@ListHero
        }
        if (subtitle.isNotBlank()) {
            com.sonora.ui.components.SubtitleLine(
                subtitle,
                explicit = explicit,
                style = MaterialTheme.typography.titleMedium,
                textAlign = LocalHeroTextAlign.current,
                modifier = Modifier.padding(top = 4.dp),
            )
        }
        Text(meta, style = MaterialTheme.typography.labelLarge, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = LocalHeroTextAlign.current, modifier = Modifier.padding(top = 6.dp))
        if (status != null) Box(Modifier.padding(top = 10.dp)) { status() }
        Spacer(Modifier.height(20.dp))
        buttons()
        Spacer(Modifier.height(16.dp))
    }
}

@Composable
fun CollectionScreen(
    browseId: String,
    contentPadding: PaddingValues,
    pageActions: SongActions,
    onBack: () -> Unit,
) {
    // Whose page this is: signing out or switching account while it's open reads it again as the
    // new one, rather than going on showing the last account's (perhaps private) copy.
    val accounts by com.sonora.data.account.AccountStore.accounts.collectAsState()
    val listeningAs by com.sonora.data.account.AccountStore.listeningAs.collectAsState()
    val session = accounts.firstOrNull { it.active }?.id to listeningAs
    val owner = remember(session) { com.sonora.data.library.LibraryCache.owner() }
    val loader = androidx.lifecycle.viewmodel.compose.viewModel<CollectionLoader>(key = "collection:${session.hashCode()}:$owner:$browseId") {
        CollectionLoader(browseId, owner)
    }
    val loadingState by loader.state.collectAsState()
    val firstPage by loader.preview.collectAsState()
    val state = firstPage?.let { UiState.Success(it) } ?: loadingState
    val listState = rememberLazyListState()
    val band = com.sonora.ui.components.rememberRubberBand()
    val isAlbum = MusicRepository.typeOf(browseId) == BrowseType.ALBUM
    val title = (state as? UiState.Success)?.data?.title.orEmpty()
    // Looking through the list, its order, and the page's own menu, as BitChord has them.
    val search = remember(browseId) { PlaylistSearch() }
    val searching = search.open
    val query = search.query
    LaunchedEffect(searching, query) {
        if (searching) listState.scrollToItem(0)
    }
    // Albums have no "Recently added": their order stays the default. Playlists open newest first.
    var order by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(if (browseId.startsWith("MPRE")) ListOrder.DEFAULT else ListOrder.RECENT) }
    var sortOpen by remember { mutableStateOf(false) }
    var moreOpen by remember { mutableStateOf(false) }
    val loaded = (state as? UiState.Success)?.data
    val context = androidx.compose.ui.platform.LocalContext.current
    // Played from often and not yet saved: the download, in this page's menu, pointed out once.
    val collectionPlays by com.sonora.data.history.ListenedCollections.plays.collectAsState()
    val downloadEntries by com.sonora.data.download.Downloads.entries.collectAsState()
    val playedOften = collectionPlays.firstOrNull { it.browseId == browseId }?.playedAt.orEmpty().size >= com.sonora.data.tips.TipRules.DOWNLOAD_AFTER_PLAYS
    val savedAll = loaded?.songs?.let { songs ->
        val pick = com.sonora.data.download.downloadSelection(songs, downloadEntries)
        pick.wanted.isEmpty() || pick.complete.size == pick.wanted.size
    } ?: true
    val downloadTip = com.sonora.ui.components.rememberTipTarget(
        com.sonora.data.tips.Tip.DOWNLOAD,
        "Listen to this a lot? Download it from here to play it without a connection.",
        enabled = playedOften && !savedAll,
    )
    // Taken out of this playlist on YouTube Music: hidden here at once, and
    // put back if YouTube Music says no.
    var removed by remember(browseId) { mutableStateOf<Set<String>>(emptySet()) }
    val removeSongs: (List<Song>) -> Unit = { songs ->
        if (songs.isNotEmpty()) {
            val ids = songs.mapTo(HashSet()) { it.videoId }
            removed = removed + ids
            com.sonora.data.library.PlaylistSync.removeFromAccountPlaylist(browseId, songs) { ok ->
                if (ok) {
                    com.sonora.data.Pills.done(
                        if (songs.size == 1) com.sonora.i18n.Tr.f("Removed \"{0}\"", songs[0].title)
                        else com.sonora.i18n.Tr.f("Removed {0} songs", songs.size),
                        context,
                    )
                } else {
                    removed = removed - ids
                    com.sonora.data.Pills.error(com.sonora.i18n.Tr.f("Couldn't remove from this playlist"), context)
                }
            }
        }
    }
    // Played from here: the album or playlist counts toward Speed dial.
    val actions = remember(pageActions, loaded) {
        loaded?.let { c ->
            pageActions.alsoOnPlay { com.sonora.data.history.ListenedCollections.played(browseId, c.title, c.subtitle, c.thumbnailUrl) }
        } ?: pageActions
    }
    val years = rememberReleaseYears(order, loaded?.songs.orEmpty())
    val shown = remember(loaded, query, order, removed, years.takeIf { order.base == ListOrder.RELEASE }) {
        val songs = loaded?.songs.orEmpty().filter { it.videoId !in removed }
        val q = query.trim()
        val found = if (q.isEmpty()) songs else songs.filter { it.title.contains(q, ignoreCase = true) || it.artist.contains(q, ignoreCase = true) }
        when (order) {
            ListOrder.DEFAULT -> found
            ListOrder.RECENT -> found.asReversed()
            ListOrder.RECENT_REVERSED -> found
            ListOrder.A_TO_Z -> found.sortedBy { it.title.lowercase() }
            ListOrder.Z_TO_A -> found.sortedByDescending { it.title.lowercase() }
            else -> order.grouped(found, years) { it }
        }
    }
    com.sonora.ui.components.PreloadCandidates("collection:$browseId", shown.take(3))


    // Songs picked together (long press, then Select): the bar over the top acts on them.
    val selection = com.sonora.ui.components.rememberSongSelection()
    // The page's background as Settings ask for it; YouTube Music's liked songs have a drawn cover, so its colour is given.
    val likes = com.sonora.ui.library.isYouTubeLikes(browseId)
    // Songs downloaded from this page are kept under it in Downloads (whole, or past five one by one).
    val downloadList = remember(loaded) {
        loaded?.let { c -> com.sonora.ui.library.DownloadedListInfo(c.browseId, c.title, c.subtitle, c.thumbnailUrl?.takeIf { it.isNotBlank() } ?: c.songs.firstOrNull()?.thumbnailUrl, c.songs.map { it.videoId }) }
    }
    androidx.compose.runtime.CompositionLocalProvider(com.sonora.ui.library.LocalDownloadList provides downloadList) {
    ListPageTint(
        coverUrl = if (likes) null else loaded?.thumbnailUrl?.takeIf { it.isNotBlank() } ?: loaded?.songs?.firstOrNull()?.thumbnailUrl,
        seed = if (likes) com.sonora.ui.library.LIKED_SEED else null,
    ) {
        // The page's menu is composed inside the tint, so its sheet wears the page's colours.
        if (moreOpen && loaded != null) ListMoreSheet(loaded, isAlbum, actions, onRefresh = { loader.reload() }, onDismiss = { moreOpen = false })
        // The page's wash is recorded for the glass buttons in its header.
        androidx.compose.runtime.CompositionLocalProvider(com.sonora.ui.components.LocalSongSelection provides selection) { com.sonora.ui.components.PageBackdropScope {
            GlassPage(Modifier.fillMaxSize().dismissPlaylistSearch(search), overlay = {
                PlaylistSearchHeader(search) {
                    val density = androidx.compose.ui.platform.LocalDensity.current
                    val heroPx = with(density) { collectionHeroHeight().roundToPx() }
                    val pastHero by remember(listState, heroPx) {
                        androidx.compose.runtime.derivedStateOf {
                            listState.firstVisibleItemIndex > 0 || listState.firstVisibleItemScrollOffset > heroPx - with(density) { 56.dp.roundToPx() }
                        }
                    }
                    val returning = rememberSearchReturn(search, listState) { i, o -> i > 0 || o > heroPx - with(density) { 56.dp.roundToPx() } }
                    val barSolid = searching || pastHero || returning
                    com.sonora.ui.library.TopNavBar(title, barSolid, onBack) {
                        // Search, order and more in one glass pill.
                        Row(
                            Modifier.height(48.dp).then(if (barSolid) Modifier else Modifier.glass(androidx.compose.foundation.shape.CircleShape)).padding(horizontal = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            androidx.compose.material3.IconButton(onClick = { if (searching) search.close() else search.open = true }) {
                                Icon(if (searching) ImageVector.vectorResource(AppIcons.Close) else ImageVector.vectorResource(AppIcons.Search), if (searching) "Stop searching" else "Search this list")
                            }
                            Box {
                                androidx.compose.material3.IconButton(onClick = { sortOpen = true }) { Icon(ImageVector.vectorResource(AppIcons.Sort), "Sort") }
                                // An album's songs aren't added to it: no "Recently added" there.
                                ListSortMenu(sortOpen, order, includeRecent = !browseId.startsWith("MPRE"), onPick = { order = it; sortOpen = false }, onDismiss = { sortOpen = false })
                            }
                            androidx.compose.material3.IconButton(onClick = { moreOpen = true }, enabled = loaded != null, modifier = Modifier.tipAnchor(downloadTip)) { Icon(ImageVector.vectorResource(AppIcons.MoreHoriz), "More") }
                        }
                    }
                }
                val listed = (state as? UiState.Success)?.data?.songs.orEmpty()
                com.sonora.ui.components.SongSelectionBar(
                    selection,
                    rows = listed.mapIndexed { i, s -> "$i:${s.videoId}" to s },
                    onAddToQueue = { picked -> picked.forEach(actions.addToQueue) },
                    onRemove = if ((state as? UiState.Success)?.data?.owned == true) ({ keys -> removeSongs(listed.filterIndexed { i, s -> "$i:${s.videoId}" in keys && s.videoId !in removed }) }) else null,
                    modifier = Modifier.align(Alignment.TopCenter),
                )
            }) {
                // The cover's blur and fade behind the songs, when Settings ask for the cover-coloured page.
                ListPageWash()
                when (val s = state) {
                    is UiState.Error -> Box(Modifier.fillMaxSize(), Alignment.Center) { ErrorState(s.message, { loader.reload() }) }
                    else -> {
                        val c = (s as? UiState.Success)?.data
                        val fallbackCover: (@Composable () -> Unit)? = when {
                            com.sonora.ui.library.isYouTubeLikes(browseId) -> ({
                                com.sonora.ui.components.LikedPlaylistCover(Modifier.fillMaxSize(), androidx.compose.ui.graphics.RectangleShape)
                            })
                            c != null && c.thumbnailUrl.isNullOrBlank() && !isAlbum -> ({
                                com.sonora.ui.components.PlaylistCover(c.title, c.songs.map { it.thumbnailUrl },
                                    Modifier.fillMaxSize(), androidx.compose.ui.graphics.RectangleShape, named = false)
                            })
                            else -> null
                        }
                        var shownCount by remember { androidx.compose.runtime.mutableIntStateOf(COLLECTION_PAGE_SIZE) }
                        val paged = shown.take(shownCount)
                        // Keyed by the song (and which copy of it), not its place: sorting or a song
                        // taken out moved every place, and each row was then made again from nothing.
                        val pagedKeys = remember(paged) { com.sonora.ui.library.songKeys(paged) }
                        ListPageList(
                            state = listState,
                            band = band,
                            contentPadding = if (searching) PaddingValues(bottom = 16.dp) else PaddingValues(bottom = contentPadding.calculateBottomPadding()),
                            modifier = Modifier.fillMaxSize().playlistSearchResults(search),
                            searching = searching,
                            header = {
                                if (c == null) {
                                    // The hero's loading shape: the cover across the
                                    // whole top, then the title, the counts and the
                                    // buttons as shapes over its foot.
                                    // Whether the loaded page will offer its save
                                    // button, from the lists already on the phone,
                                    // so the shapes match the hero's (its rule is
                                    // spelt out where the hero's buttons are made).
                                    val savedLists by com.sonora.data.library.LibraryStore.savedLists.collectAsState()
                                    val saved = savedLists.any { it.browseId == browseId }
                                    val accountLists by com.sonora.data.library.LibraryCache.playlists.collectAsState()
                                    val showSave = saved || accountLists.none { it.browseId?.removePrefix("VL") == browseId.removePrefix("VL") }
                                    ListHero(cover = { m -> Placeholder(m, androidx.compose.ui.graphics.RectangleShape) }, band = band, listState = listState) {
                                        run {
                                            Placeholder(Modifier.width(200.dp).height(26.dp))
                                            Placeholder(Modifier.padding(top = 10.dp).width(140.dp).height(16.dp))
                                            Row(Modifier.fillMaxWidth().padding(top = 20.dp), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                                                Placeholder(Modifier.size(56.dp), androidx.compose.foundation.shape.CircleShape)
                                                Placeholder(Modifier.weight(1f).height(56.dp), CircleShape)
                                                if (showSave) Placeholder(Modifier.size(56.dp), androidx.compose.foundation.shape.CircleShape)
                                            }
                                            Spacer(Modifier.height(16.dp))
                                        }
                                    }
                                } else {
                                    val own = rememberOwnPlaylist(c)
                                    CollectionHero(
                                        title = c.title,
                                        subtitle = if (isAlbum) c.subtitle else "",
                                        explicit = isAlbum && c.songs.any { it.isExplicit == true },
                                        meta = playlistMeta(c.songs),
                                        // Liked Music has its own heart cover: YouTube sends its top song's art for it.
                                        thumbnailUrl = if (com.sonora.ui.library.isYouTubeLikes(browseId)) null else c.thumbnailUrl,
                                        fallbackCover = fallbackCover,
                                        band = band,
                                        listState = listState,
                                        kind = if (isAlbum) "Album" else "Playlist",
                                        buttons = {
                                            val savedLists by com.sonora.data.library.LibraryStore.savedLists.collectAsState()
                                            val saved = savedLists.any { it.browseId == c.browseId }
                                            // Already in the account's library (made there, or saved there): nothing for a plus to add.
                                            val accountLists by com.sonora.data.library.LibraryCache.playlists.collectAsState()
                                            val inAccount = own != null || accountLists.any { it.browseId?.removePrefix("VL") == c.browseId.removePrefix("VL") }
                                            // Saved to the account's library on YouTube Music (made by someone else): the
                                            // button shows it saved, and takes it out of the library, asked first.
                                            val accountSaved = rememberAccountSaved(c, own != null)
                                            ListPlayRow(
                                                enabled = c.songs.isNotEmpty(),
                                                saved = saved || accountSaved.saved,
                                                onPlay = { actions.playAll(shown.ifEmpty { c.songs }, 0, false, c.title) },
                                                showPause = actions.queueSource == c.title && actions.currentVideoId != null && actions.isSounding,
                                                onToggle = if (actions.queueSource == c.title && actions.currentVideoId != null) actions.togglePlayPause else null,
                                                busy = actions.queueSource == c.title && actions.currentVideoId != null && actions.isPlaying && !actions.isSounding,
                                                onShuffle = { actions.playAll(shown.ifEmpty { c.songs }, 0, true, c.title) },
                                                onSmartShuffle = { actions.smartShuffle(shown.ifEmpty { c.songs }, c.title) },
                                                onSave = when {
                                                    accountSaved.saved && !saved -> accountSaved.ask
                                                    inAccount && !saved -> null
                                                    else -> ({ com.sonora.data.library.LibraryStore.setSaved(com.sonora.data.library.SavedList(c.browseId, c.title, c.subtitle, c.thumbnailUrl), !saved) })
                                                },
                                                modifier = Modifier.fillMaxWidth(),
                                            )
                                        },
                                    )
                                }
                            },
                        ) {
                            if (firstPage != null && loadingState is UiState.Error) item(key = "retry-pages") {
                                androidx.compose.material3.TextButton(onClick = { loader.reload() }) { Text("Some tracks couldn't load. Retry") }
                            }
                            if (c == null) {
                                items(8) { SongRowPlaceholder() }
                            } else {
                                itemsIndexed(paged, key = { i, _ -> pagedKeys[i] }, contentType = { _, _ -> "browse-song-row" }) { i, song ->
                                    SongListItem(
                                        song = song,
                                        onClick = { actions.playAll(shown, i, false, c.title) },
                                        isCurrent = song.videoId == actions.currentVideoId,
                                        isPlaying = actions.isPlaying,
                                        leading = if (isAlbum) {
                                            {
                                                Box(Modifier.size(width = 28.dp, height = 52.dp), Alignment.Center) {
                                                    Text(
                                                        "${c.songs.indexOf(song).takeIf { it >= 0 }?.plus(1) ?: (i + 1)}",
                                                        style = MaterialTheme.typography.titleMedium,
                                                        color = if (song.videoId == actions.currentVideoId) MaterialTheme.colorScheme.primary
                                                        else MaterialTheme.colorScheme.onSurfaceVariant,
                                                    )
                                                }
                                            }
                                        } else {
                                            null
                                        },
                                        onPlayNext = { actions.playNext(song) },
                                        onAddToQueue = { actions.addToQueue(song) },
                                        onRemoveFromPlaylist = if (c.owned == true) ({ removeSongs(listOf(song)) }) else null,
                                        onSwipeRemove = if (c.owned == true) ({ removeSongs(listOf(song)) }) else null,
                                        selectKey = "${c.songs.indexOf(song).takeIf { it >= 0 } ?: i}:${song.videoId}",
                                    )
                                }
                            }
                            if (shownCount < shown.size) item(key = "collection-more") {
                                LaunchedEffect(shownCount) {
                                    kotlinx.coroutines.delay(700)
                                    shownCount += COLLECTION_PAGE_SIZE
                                }
                                Box(Modifier.fillMaxWidth().padding(20.dp), contentAlignment = Alignment.Center) {
                                    com.sonora.ui.theme.AppLoading()
                                }
                            }

                        }
                    }
                }
            }
        } }
    }
    }
}
