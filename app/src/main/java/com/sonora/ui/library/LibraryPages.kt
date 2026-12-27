package com.sonora.ui.library

import com.sonora.ui.browse.grouped
import com.sonora.ui.theme.AppShapes
import androidx.compose.foundation.shape.CircleShape

import com.sonora.ui.pageBleed
import com.sonora.ui.pageBox
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.layout
import dev.chrisbanes.haze.hazeEffect
import androidx.compose.animation.core.animateTo
import com.sonora.ui.components.pinnedToTop
import com.sonora.ui.components.menuClickable
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.selectable
import androidx.compose.ui.platform.testTag
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.windowInsetsTopHeight
import com.sonora.ui.components.glass
import com.sonora.ui.components.iconRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.aspectRatio
import com.sonora.data.settings.AppSettings
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import com.sonora.ui.browse.playlistSearchResults
import com.sonora.ui.browse.coverWash
import com.sonora.ui.browse.dismissPlaylistSearch
import com.sonora.ui.theme.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import com.sonora.ui.theme.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.graphics.drawscope.clipRect
import kotlinx.coroutines.isActive
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sonora.data.MusicRepository
import com.sonora.data.account.AccountStore
import com.sonora.data.download.DownloadState
import com.sonora.data.download.Downloads
import com.sonora.data.history.History
import com.sonora.data.library.LibraryStore
import com.sonora.data.library.PlaylistLinks
import com.sonora.data.library.PlaylistSync
import com.sonora.data.library.LikedSync
import com.sonora.data.library.YtmSync
import com.sonora.data.model.CARD_ART_PX
import com.sonora.data.model.PlaylistPrivacy
import com.sonora.data.model.ShelfItem
import com.sonora.data.model.Song
import com.sonora.data.model.artworkAt
import com.sonora.data.model.HEADER_ART_PX
import com.sonora.data.subsonic.Subsonic
import com.sonora.ui.ScreenCache
import com.sonora.ui.browse.SongActions
import com.sonora.ui.components.AccountCopyOptions
import com.sonora.ui.components.Artwork
import com.sonora.ui.components.coverMorphCard
import com.sonora.ui.components.FloatingDialog
import com.sonora.ui.components.GlassIconButton
import com.sonora.ui.components.MessageState
import com.sonora.ui.components.NowPlayingBars
import com.sonora.ui.components.PageHeader
import com.sonora.ui.components.PrivacySheet
import com.sonora.ui.components.PrivateShareDialog
import com.sonora.ui.components.SectionHeader
import com.sonora.ui.components.SheetButton
import com.sonora.ui.components.SheetTone
import com.sonora.ui.components.SongListItem
import com.sonora.ui.components.meaning
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.launch
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons

/** Songs saved for offline listening, newest first, including ones still on their way; and the playlists downloaded whole. */
@Composable
fun DownloadsScreen(contentPadding: PaddingValues, actions: SongActions, onBack: () -> Unit, onOpenList: (String) -> Unit = {}) {
    val context = LocalContext.current
    val entries by Downloads.entries.collectAsState()
    val downloadedLists by com.sonora.data.download.DownloadedLists.lists.collectAsState()
    val list = remember(entries) { entries.values.sortedByDescending { it.addedAt } }
    val ready = remember(list) { list.filter { it.state == DownloadState.DONE }.map { it.song.toSong() } }
    // Lists downloaded whole with something of theirs still here, and playlists more than five
    // of whose songs were downloaded one by one; with how many are on the phone.
    val lists = remember(downloadedLists, entries) {
        downloadedLists.mapNotNull { l ->
            val have = l.songIds.count { entries[it]?.state == DownloadState.DONE }
            val kept = l.songIds.count { it in entries }
            if (com.sonora.data.download.DownloadedLists.shows(l, if (l.whole) kept else have)) l to have else null
        }
    }
    var tab by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(DownloadsTab.SONGS) }
    // Songs can be picked together, as on a playlist: long-press one and Select, then remove
    // the picked downloads (or add them to a playlist or the queue) at once.
    val selection = com.sonora.ui.components.rememberSongSelection()
    val selectionRows = remember(list) { list.map { it.song.videoId to it.song.toSong() } }
    LaunchedEffect(tab) { if (tab != DownloadsTab.SONGS) selection.clear() }
    androidx.compose.runtime.CompositionLocalProvider(com.sonora.ui.components.LocalSongSelection provides selection) {
        Box(Modifier.fillMaxSize()) {
            LazyColumn(contentPadding = contentPadding, modifier = Modifier.fillMaxSize()) {
                item { PageHeader(com.sonora.ui.theme.tr("Downloads"), onBack = onBack) }
                if (list.isEmpty()) {
                    item {
                        MessageState(ImageVector.vectorResource(AppIcons.Download), "No downloads yet", Modifier.padding(top = 32.dp), message = "Pick Download from any song's menu to keep it for offline listening.")
                    }
                    return@LazyColumn
                }
                item {
                    com.sonora.ui.components.PillSegmented(DownloadsTab.entries, tab, { it.label(list.size, lists.size) }, { tab = it },
                        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp))
                }
                if (tab == DownloadsTab.PLAYLISTS) {
                    if (lists.isEmpty()) item {
                        MessageState(ImageVector.vectorResource(AppIcons.QueueMusic), "No playlists downloaded", Modifier.padding(top = 32.dp),
                            message = "Download a playlist or album from its page, or more than five of its songs, and it shows here.")
                    }
                    items(lists, key = { "list:${it.first.id}" }) { (l, have) ->
                        PlaylistRow(
                            l.thumbnailUrl, l.title,
                            if (l.whole) com.sonora.i18n.Tr.f("{0} of {1} downloaded · plays offline", have, l.songIds.size)
                            else com.sonora.i18n.Tr.f("{0} songs downloaded · plays offline", have),
                            { onOpenList(l.id) }, Modifier.animateItem(),
                        )
                    }
                    return@LazyColumn
                }
                item {
                    PlayButtons(
                        onPlay = { actions.playAll(ready, 0, false, "Downloads") },
                        onShuffle = { actions.playAll(ready, 0, true, "Downloads") },
                        showPause = actions.queueSource == "Downloads" && actions.currentVideoId != null && actions.isSounding,
                        onToggle = if (actions.queueSource == "Downloads" && actions.currentVideoId != null) actions.togglePlayPause else null,
                        busy = actions.queueSource == "Downloads" && actions.currentVideoId != null && actions.isPlaying && !actions.isSounding,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    )
                }
                items(list, key = { it.song.videoId }) { e ->
                    val song = e.song.toSong()
                    SongListItem(
                        song = if (e.state == DownloadState.FAILED) song.copy(durationText = "Failed · tap to retry") else song,
                        onClick = {
                            when (e.state) {
                                DownloadState.DONE -> actions.playAll(ready, ready.indexOfFirst { it.videoId == song.videoId }.coerceAtLeast(0), false, "Downloads")
                                DownloadState.FAILED -> Downloads.retry(context, song.videoId)
                                else -> Unit
                            }
                        },
                        modifier = Modifier.animateItem(),
                        isCurrent = song.videoId == actions.currentVideoId,
                        isPlaying = actions.isPlaying,
                        onPlayNext = { actions.playNext(song) },
                        onAddToQueue = { actions.addToQueue(song) },
                        tag = if (e.state == DownloadState.DONE) ({ DownloadQualityTag(e) }) else null,
                    )
                }
            }
            com.sonora.ui.components.SongSelectionBar(
                selection,
                rows = selectionRows,
                onAddToQueue = { picked -> picked.forEach(actions.addToQueue) },
                modifier = Modifier.align(Alignment.TopCenter),
                onRemove = { ids ->
                    ids.forEach { Downloads.remove(context, it) }
                    com.sonora.data.Pills.done(
                        if (ids.size == 1) com.sonora.i18n.Tr.t("Removed 1 download") else com.sonora.i18n.Tr.f("Removed {0} downloads", ids.size),
                        context,
                    )
                },
                removeLabel = "Remove download",
                offerDownload = false,
            )
        }
    }
}

/**
 * A downloaded song's quality as a small label: Hi-Res Lossless, Lossless or Dolby in the
 * accent colour, with the lossless wave or Dolby's logo, a lossy file's tier quietly in outline.
 */
@Composable
internal fun DownloadQualityTag(entry: com.sonora.data.download.DownloadEntry) {
    val tier = remember(entry.codec, entry.path, entry.bits, entry.sampleRate, entry.bytes, entry.source) {
        val duration = entry.song.durationText?.split(':')?.mapNotNull { it.trim().toLongOrNull() }
            ?.takeIf { it.isNotEmpty() }?.fold(0L) { acc, part -> acc * 60 + part }?.times(1000) ?: 0L
        com.sonora.data.download.DownloadedCopy.tier(entry, duration)
    }
    val colors = MaterialTheme.colorScheme
    val best = tier == com.sonora.data.download.DownloadedCopy.Tier.HI_RES || tier == com.sonora.data.download.DownloadedCopy.Tier.LOSSLESS || tier == com.sonora.data.download.DownloadedCopy.Tier.DOLBY || tier == com.sonora.data.download.DownloadedCopy.Tier.DOLBY_ATMOS
    val shape = RoundedCornerShape(5.dp)
    Row(
        Modifier
            .then(if (best) Modifier.background(colors.primary.copy(alpha = 0.14f), shape) else Modifier.border(1.dp, colors.outlineVariant, shape))
            .padding(horizontal = 5.dp, vertical = 1.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val dolby = tier == com.sonora.data.download.DownloadedCopy.Tier.DOLBY || tier == com.sonora.data.download.DownloadedCopy.Tier.DOLBY_ATMOS
        if (dolby || tier == com.sonora.data.download.DownloadedCopy.Tier.HI_RES || tier == com.sonora.data.download.DownloadedCopy.Tier.LOSSLESS) {
            // Dolby's own logo for a Dolby file, the lossless wave for a lossless one.
            Icon(
                ImageVector.vectorResource(if (dolby) AppIcons.Dolby else AppIcons.GraphicEq), null,
                Modifier.size(if (dolby) 14.dp else 11.dp).padding(end = 1.dp), tint = colors.primary,
            )
            Spacer(Modifier.width(2.dp))
        }
        Text(
            tier.label,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.SemiBold,
            color = if (best) colors.primary else colors.onSurfaceVariant,
            maxLines = 1,
        )
    }
}

private enum class DownloadsTab {
    SONGS, PLAYLISTS;
    fun label(songs: Int, lists: Int) = when (this) {
        SONGS -> com.sonora.i18n.Tr.f("Songs · {0}", songs)
        PLAYLISTS -> com.sonora.i18n.Tr.f("Playlists · {0}", lists)
    }
}

/**
 * The playlist pages' top bar: transparent over a page's hero, then solid -
 * status bar included - once [solid] says the hero has scrolled away. One
 * small box fading between two colours, so it costs nothing per frame.
 */
@Composable
fun TopNavBar(
    title: String,
    solid: Boolean,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {},
) {
    // Once the hero has scrolled away the bar frosts in: the songs under it blur and take the
    // page's colour, and the frost thins out over a short tail below the bar rather than
    // ending at a hard line. Where blur is off, a near-solid wash of the page colour instead.
    val frost by androidx.compose.animation.core.animateFloatAsState(if (solid) 1f else 0f, androidx.compose.animation.core.tween(240), label = "topNavFrost")
    val haze = com.sonora.ui.components.LocalHazeState.current
    val page = MaterialTheme.colorScheme.background
    // The bar's frost answers to the Frosted top edge setting, like the
    // strip at the root does: with it off, the bar is the plain page
    // colour and nothing blurs under it.
    val edgeFrost = AppSettings.ui.collectAsState().value.frostedTopEdge
    val density = androidx.compose.ui.platform.LocalDensity.current.density
    var tall by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    val below = LocalNavFrostBelow.current
    val bleed = com.sonora.ui.LocalPageBleed.current
    // On a washed page the frost paints the page's own wash (see
    // LocalPageWash), mapped to the screen's height so its colours line
    // up with the backdrop's at every point; a flat colour never could.
    val wash = com.sonora.ui.components.LocalPageWash.current
    val screenHeight = androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp * density
    Box(modifier.fillMaxWidth()) {
        if (frost > 0f) {
            Box(
                Modifier
                    .matchParentSize()
                    // Across the window on a wide one, as the page under it is: the back
                    // button and title below stay where they are.
                    .pageBleed()
                    .layout { measurable, constraints ->
                        // Drawn taller than the bar by the tail, and by whatever sits under it as part
                        // of it (a list's search field); the bar's own size is unchanged.
                        val h = constraints.maxHeight + below.roundToPx() + NAV_FROST_TAIL.roundToPx()
                        val p = measurable.measure(constraints.copy(minHeight = h, maxHeight = h))
                        layout(constraints.maxWidth, constraints.maxHeight) { p.place(0, 0) }
                    }
                    .onSizeChanged { tall = it.height }
                    .then(
                        if (!edgeFrost) {
                            // No blur at all: the page colour, solid over the bar
                            // itself and easing out over the tail below it.
                            if (wash == null) {
                                Modifier.graphicsLayer { alpha = frost }.drawBehind {
                                    val solidTo = ((size.height - (below.value + NAV_FROST_TAIL.value) * density) / size.height).coerceIn(0f, 1f)
                                    drawRect(Brush.verticalGradient(0f to page, solidTo to page, 1f to page.copy(alpha = 0f)))
                                }
                            } else {
                                // The wash, masked out over the tail in an offscreen
                                // layer (the cover fades' own technique): an erase
                                // blend in the open would eat through the page
                                // under the bar once the frost sits at full alpha.
                                Modifier.graphicsLayer { alpha = frost; compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }.drawWithContent {
                                    drawContent()
                                    val solidTo = ((size.height - (below.value + NAV_FROST_TAIL.value) * density) / size.height).coerceIn(0f, 1f)
                                    drawPageWash(wash, screenHeight, 1f, bleed)
                                    drawRect(Brush.verticalGradient(0f to Color.Black, solidTo to Color.Black, 1f to Color.Transparent), blendMode = androidx.compose.ui.graphics.BlendMode.DstIn)
                                }
                            }
                        } else if (haze == null) {
                            if (wash == null) {
                                Modifier.graphicsLayer { alpha = frost }.drawBehind {
                                    drawRect(Brush.verticalGradient(0f to page.copy(alpha = 0.95f), 0.72f to page.copy(alpha = 0.88f), 1f to page.copy(alpha = 0f)))
                                }
                            } else {
                                Modifier.graphicsLayer { alpha = frost; compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }.drawWithContent {
                                    drawContent()
                                    drawPageWash(wash, screenHeight, 0.95f, bleed)
                                    drawRect(Brush.verticalGradient(0f to Color.Black, 0.72f to Color.Black.copy(alpha = 0.926f), 1f to Color.Transparent), blendMode = androidx.compose.ui.graphics.BlendMode.DstIn)
                                }
                            }
                        } else {
                            Modifier.hazeEffect(haze) {
                                alpha = frost
                                // The blur already samples the real backdrop; over a
                                // wash the tint only veils it, kept thin so the
                                // backdrop's own colours stay in charge.
                                backgroundColor = wash?.tint ?: page
                                tints = listOf(dev.chrisbanes.haze.HazeTint((wash?.tint ?: page).copy(alpha = if (wash == null) 0.5f else 0.22f)))
                                blurRadius = 28.dp
                                noiseFactor = 0.03f
                                progressive = dev.chrisbanes.haze.HazeProgressive.verticalGradient(
                                    easing = androidx.compose.animation.core.EaseIn,
                                    startY = tall - NAV_FROST_TAIL.value * density * 1.6f,
                                    startIntensity = 1f,
                                    endY = tall.toFloat(),
                                    endIntensity = 0f,
                                )
                            }
                        },
                    ),
            )
        }
        Column(Modifier.fillMaxWidth()) {
            Spacer(Modifier.windowInsetsTopHeight(WindowInsets.statusBars))
            Row(
                Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier.size(48.dp)
                        .then(if (solid) Modifier else Modifier.glass(androidx.compose.foundation.shape.CircleShape))
                        .clickable(onClickLabel = "Back", onClick = onBack),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(ImageVector.vectorResource(AppIcons.ArrowBack), "Back", tint = MaterialTheme.colorScheme.onSurface)
                }
                if (solid) {
                    Spacer(Modifier.width(6.dp))
                    Text(
                        title,
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                } else {
                    Spacer(Modifier.weight(1f))
                }
                actions()
            }
        }
    }
}

/**
 * A page's wash painted in a top bar's frost: the same gradient and glow
 * the page draws behind itself, mapped to the screen's height so the
 * colours line up with the backdrop at every point, at [alpha]. The
 * caller masks it out over the frost's tail.
 */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawPageWash(
    wash: com.sonora.ui.components.PageWash,
    screenHeight: Float,
    alpha: Float,
    bleed: com.sonora.ui.PageBleed?,
) {
    // Placed by the page's own box, as the page's wash places its glow (see coverWash).
    val (left, width) = pageBox(bleed)
    drawRect(Brush.verticalGradient(*com.sonora.ui.browse.pageWashStops(wash.tint, wash.base), startY = 0f, endY = screenHeight), alpha = alpha)
    drawRect(
        Brush.radialGradient(
            listOf(wash.glow.copy(alpha = 0.65f), Color.Transparent),
            center = androidx.compose.ui.geometry.Offset(left + width * 0.9f, screenHeight * 0.3f),
            radius = maxOf(width, screenHeight * 0.7f).coerceAtLeast(1f),
        ),
        alpha = alpha,
    )
}

/** How far a top bar's frost reaches below it, thinning out. */
private val NAV_FROST_TAIL = 22.dp

/**
 * How far below the top bar its frost reaches before its soft tail: the height of what sits
 * under the bar as part of it, a list's search field. One frost for both, so the field doesn't
 * sit on a band of its own colour with a hard line where the bar's frost ends.
 */
internal val LocalNavFrostBelow = androidx.compose.runtime.compositionLocalOf { 0.dp }

/** Songs liked in the app (and on YouTube Music, when signed in). */
@Composable
fun LikedScreen(contentPadding: PaddingValues, actions: SongActions, onBack: () -> Unit) {
    val liked by LibraryStore.liked.collectAsState()
    val storeReady by LibraryStore.ready.collectAsState()
    val signedIn by AccountStore.signedIn.collectAsState()
    LaunchedEffect(signedIn) { if (signedIn) LikedSync.sync() }
    val songs = remember(liked) { liked.map { it.toSong() } }
    // The library's whole length, from the same durations the rows show.
    val totalSeconds = remember(songs) {
        songs.sumOf { song ->
            val parts = song.durationText?.split(':')?.mapNotNull { it.trim().toLongOrNull() } ?: return@sumOf 0L
            when (parts.size) {
                1 -> parts[0]
                2 -> parts[0] * 60 + parts[1]
                3 -> parts[0] * 3_600 + parts[1] * 60 + parts[2]
                else -> 0L
            }
        }
    }
    // The library is revealed a page at a time: with a thousand songs, laying
    // out every row up front is what makes the page stutter. A loader at the
    // end of what's shown brings in the next page, then moves down with it.
    // Not keyed on the library: a sync landing mid-scroll re-emits it, and
    // resetting the count there would collapse the list back to one page.
    var shownCount by remember { androidx.compose.runtime.mutableIntStateOf(PAGE_SIZE) }
    val listState = androidx.compose.foundation.lazy.rememberLazyListState()
    val band = com.sonora.ui.components.rememberRubberBand()
    // The top bar turns solid once the hero's title zone has scrolled under it:
    // a derived flag, so it costs a recomposition only when it flips.
    val density = androidx.compose.ui.platform.LocalDensity.current
    val heroHeightPx = with(density) { com.sonora.ui.browse.collectionHeroHeight().toPx() }
    val barHeightPx = with(density) { 56.dp.toPx() }
    // Keyed on the sizes, so turning the phone works the threshold out again.
    val barSolid by remember(heroHeightPx, barHeightPx) {
        androidx.compose.runtime.derivedStateOf {
            listState.firstVisibleItemIndex > 0 || listState.firstVisibleItemScrollOffset > heroHeightPx - barHeightPx
        }
    }
    val selection = com.sonora.ui.components.rememberSongSelection()
    val context = LocalContext.current
    // Looking through the library, its order, and the page's own menu, as the
    // playlist pages have them.
    val search = remember { com.sonora.ui.browse.PlaylistSearch() }
    val searching = search.open
    val query = search.query
    var order by remember { mutableStateOf(com.sonora.ui.browse.ListOrder.RECENT) }
    var sortOpen by remember { mutableStateOf(false) }
    var moreOpen by remember { mutableStateOf(false) }
    LaunchedEffect(searching, query) {
        if (searching) listState.scrollToItem(0)
    }
    val years = com.sonora.ui.browse.rememberReleaseYears(order, songs)
    val shown = remember(songs, query, order, years.takeIf { order.base == com.sonora.ui.browse.ListOrder.RELEASE }) {
        val q = query.trim()
        val found = if (q.isEmpty()) songs else songs.filter { it.title.contains(q, true) || it.artist.contains(q, true) }
        when (order) {
            com.sonora.ui.browse.ListOrder.DEFAULT -> found
            // Liked is kept newest like first already.
            com.sonora.ui.browse.ListOrder.RECENT -> found
            com.sonora.ui.browse.ListOrder.RECENT_REVERSED -> found.asReversed()
            com.sonora.ui.browse.ListOrder.A_TO_Z -> found.sortedBy { it.title.lowercase() }
            com.sonora.ui.browse.ListOrder.Z_TO_A -> found.sortedByDescending { it.title.lowercase() }
            else -> order.grouped(found, years) { it }
        }
    }
    val selectionRows = remember(shown) { shown.map { it.videoId to it } }

    // The page's background as Settings ask for it: from the newest liked song's cover when the
    // Liked cover setting is on, or Liked Music's own purple.
    // With the setting off it is coloured from the heart cover's own purple, as the cover is.
    val likedCoverUrl = if (AppSettings.ui.collectAsState().value.likedCoverFromLatest) {
        songs.firstOrNull()?.thumbnailUrl?.takeIf { it.isNotBlank() }
    } else {
        null
    }
    androidx.compose.runtime.CompositionLocalProvider(LocalDownloadList provides remember(songs, likedCoverUrl) { DownloadedListInfo("liked", com.sonora.i18n.Tr.t("Liked Music"), "", likedCoverUrl ?: songs.firstOrNull()?.thumbnailUrl, songs.map { it.videoId }) }) {
        com.sonora.ui.browse.ListPageTint(coverUrl = likedCoverUrl, seed = LIKED_SEED) {
            // The page's menu is composed inside the tint, so its sheet wears the page's colours.
            if (moreOpen) LikedMoreSheet(songs, actions) { moreOpen = false }
            // The page's wash is recorded for the glass buttons in its header.
            androidx.compose.runtime.CompositionLocalProvider(com.sonora.ui.components.LocalSongSelection provides selection) { com.sonora.ui.components.PageBackdropScope {
                com.sonora.ui.components.GlassPage(Modifier.fillMaxSize().dismissPlaylistSearch(search), overlay = {
                    com.sonora.ui.browse.PlaylistSearchHeader(search) {
                        val returning = com.sonora.ui.browse.rememberSearchReturn(search, listState) { i, o -> i > 0 || o > heroHeightPx - barHeightPx }
                        val topSolid = searching || barSolid || returning
                        TopNavBar("Liked Music", topSolid, onBack) {
                            Row(Modifier.height(48.dp).then(if (topSolid) Modifier else Modifier.glass(androidx.compose.foundation.shape.CircleShape)).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                                IconButton(onClick = { if (searching) search.close() else search.open = true }) {
                                    Icon(if (searching) ImageVector.vectorResource(AppIcons.Close) else ImageVector.vectorResource(AppIcons.Search), "Search this list")
                                }
                                Box {
                                    IconButton(onClick = { sortOpen = true }) { Icon(ImageVector.vectorResource(AppIcons.Sort), "Sort") }
                                    com.sonora.ui.browse.ListSortMenu(sortOpen, order, onPick = { order = it; sortOpen = false }, onDismiss = { sortOpen = false })
                                }
                                IconButton(onClick = { moreOpen = true }) { Icon(ImageVector.vectorResource(AppIcons.MoreHoriz), "More") }
                            }
                        }
                    }
                    com.sonora.ui.components.SongSelectionBar(
                        selection,
                        rows = selectionRows,
                        onAddToQueue = { picked -> picked.forEach(actions.addToQueue) },
                        modifier = Modifier.align(Alignment.TopCenter),
                        onRemove = { keys ->
                            val gone = songs.filter { it.videoId in keys }
                            gone.forEach { LibraryStore.setLiked(it, false) }
                            com.sonora.data.Pills.done(com.sonora.i18n.Tr.f("Removed {0} from Liked", gone.size), context)
                        },
                        removeLabel = "Unlike",
                    )
                }) {
                    // The cover's blur and fade behind the songs, when Settings ask for the cover-coloured page.
                    com.sonora.ui.browse.ListPageWash()
                    // The hero runs to the very top of the screen, so the list keeps only the
                    // bottom inset (room for the dock); the hero carries its own top shade.
                    com.sonora.ui.browse.ListPageList(
                        state = listState,
                        band = band,
                        contentPadding = PaddingValues(bottom = contentPadding.calculateBottomPadding()),
                        modifier = Modifier.fillMaxSize().playlistSearchResults(search),
                        searching = searching,
                        headerKey = "liked-hero",
                        header = if (!storeReady) ({ LikedSkeleton(band, listState) }) else ({
                            LikedHero(
                                songs.firstOrNull(), songs.size, totalSeconds,
                                onPlay = { actions.playAll(shown, 0, false, "Liked Music") },
                                onShuffle = { actions.playAll(shown, 0, true, "Liked Music") },
                                onSmartShuffle = { actions.smartShuffle(shown, "Liked Music") },
                                showPause = actions.queueSource == "Liked Music" && actions.currentVideoId != null && actions.isSounding,
                                onToggle = if (actions.queueSource == "Liked Music" && actions.currentVideoId != null) actions.togglePlayPause else null,
                                busy = actions.queueSource == "Liked Music" && actions.currentVideoId != null && actions.isPlaying && !actions.isSounding,
                                band = band,
                                listState = listState,
                            )
                        }),
                    ) {
                        if (!storeReady) {
                            items(8) { com.sonora.ui.components.SongRowPlaceholder() }
                            return@ListPageList
                        }
                        if (songs.isEmpty()) {
                            item {
                                MessageState(ImageVector.vectorResource(AppIcons.Favorite), "No liked songs", Modifier.padding(top = 32.dp), message = "Tap the heart in the player, or Like in a song's menu.")
                            }
                            return@ListPageList
                        }
                        if (shown.isEmpty()) item { Text(com.sonora.ui.theme.tr("No matching songs"), Modifier.padding(24.dp)) }
                        itemsIndexed(shown.take(shownCount), key = { _, s -> s.videoId }, contentType = { _, _ -> "song-row" }) { i, song ->
                            SongListItem(
                                song = song,
                                onClick = { actions.playAll(shown, i, false, "Liked Music") },
                                modifier = Modifier.animateItem(),
                                isCurrent = song.videoId == actions.currentVideoId,
                                isPlaying = actions.isPlaying,
                                onPlayNext = { actions.playNext(song) },
                                onAddToQueue = { actions.addToQueue(song) },
                            )
                        }
                        if (shownCount < shown.size) {
                            item(key = "liked-more") {
                                // Reached the end of what's shown: the app's loader turns
                                // for a beat, the next page lands, and the loader moves
                                // down with the end (or is gone, on the last page).
                                LaunchedEffect(shownCount) {
                                    kotlinx.coroutines.delay(700)
                                    shownCount = minOf(shownCount + PAGE_SIZE, shown.size)
                                }
                                Box(Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) {
                                    com.sonora.ui.theme.AppLoading()
                                }
                            }
                        }
                    }
                }
            } }
        }
    }
}

/**
 * The Liked page's own menu, as a playlist page's menu: the cover and the
 * name, then what can be done with the whole library.
 */
@Composable
private fun LikedMoreSheet(
    songs: List<Song>,
    actions: SongActions,
    onDismiss: () -> Unit,
) {
    val fromList = com.sonora.ui.library.LocalDownloadList.current
    val context = LocalContext.current
    com.sonora.ui.components.FloatingCard(
        onDismiss = onDismiss,
        contentPadding = PaddingValues(0.dp),
        expandable = true,
        startExpanded = false,
        fullFraction = 1f,
        header = {
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                com.sonora.ui.components.LikedPlaylistCover(Modifier.size(56.dp))
                Spacer(Modifier.width(14.dp))
                Column(Modifier.weight(1f)) {
                    Text("Liked Music", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(com.sonora.ui.share.ListShare.countLine(songs.size), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                }
            }
            androidx.compose.material3.HorizontalDivider(Modifier.padding(vertical = 6.dp), color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.4f))
        },
    ) {
        val card = com.sonora.ui.components.LocalFloatingCard.current
        val close: () -> Unit = { card?.close() ?: onDismiss() }
        Column {
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.PlaylistPlay), "Play next") {
                close()
                songs.asReversed().forEach(actions.playNext)
            }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.QueueMusic), "Add to queue") {
                close()
                songs.forEach(actions.addToQueue)
            }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Download), "Download all") {
                close()
                com.sonora.data.tips.Tips.done(com.sonora.data.tips.Tip.DOWNLOAD)
                songs.forEach { com.sonora.data.download.Downloads.enqueue(context, it) }
                fromList?.keepWhole(songs)
                com.sonora.data.Pills.done(com.sonora.i18n.Tr.f("Downloading {0} songs", songs.size), context)
            }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Share), "Share") {
                close()
                com.sonora.ui.share.ListShare.shareLocal(context, "Liked Music", songs)
            }
            Spacer(Modifier.height(8.dp))
        }
    }
}

/**
 * The Liked page while the stored library is still being read: the hero's
 * shape as a skeleton - the cover across the whole top, fading at its foot,
 * with the title, the counts and the two buttons as bars over the fade.
 */
@Composable
private fun LikedSkeleton(band: com.sonora.ui.components.RubberBandOverscroll? = null, listState: androidx.compose.foundation.lazy.LazyListState? = null) {
    com.sonora.ui.browse.ListHero(cover = { m -> com.sonora.ui.components.Placeholder(m, androidx.compose.ui.graphics.RectangleShape) }, band = band, listState = listState) {
        run {
            com.sonora.ui.components.Placeholder(Modifier.width(200.dp).height(26.dp))
            com.sonora.ui.components.Placeholder(Modifier.padding(top = 10.dp).width(140.dp).height(16.dp))
            Row(Modifier.fillMaxWidth().padding(top = 20.dp), horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(8.dp)) {
                com.sonora.ui.components.Placeholder(Modifier.weight(1f).height(52.dp), CircleShape)
                com.sonora.ui.components.Placeholder(Modifier.weight(1f).height(52.dp), CircleShape)
            }
            Spacer(Modifier.height(16.dp))
        }
    }
}

/** How many liked songs the page lays out at a time; see LikedScreen. */
private const val PAGE_SIZE = 50

/**
 * The Liked page's hero: its cover is Liked Music's own (the thumb on its
 * purple-pink gradient), or the newest liked song's artwork when Settings ask
 * for it, full-bleed or framed as Settings ask, with the title and the
 * library's size and the play buttons.
 */
@Composable
private fun LikedHero(
    latest: Song?, count: Int, totalSeconds: Long,
    onPlay: () -> Unit, onShuffle: () -> Unit, onSmartShuffle: () -> Unit,
    showPause: Boolean = false, onToggle: (() -> Unit)? = null,
    busy: Boolean = false,
    band: com.sonora.ui.components.RubberBandOverscroll? = null,
    listState: androidx.compose.foundation.lazy.LazyListState? = null,
) {
    // The newest song's art when Settings ask for it and there is one;
    // otherwise Liked Music's own heart cover, as on YouTube Music.
    val fromLatest = AppSettings.ui.collectAsState().value.likedCoverFromLatest
    val latestUrl = latest?.thumbnailUrl?.takeIf { it.isNotBlank() }
    com.sonora.ui.browse.ListHero(
        cover = { m ->
            if (fromLatest && latestUrl != null) Artwork(latestUrl.artworkAt(com.sonora.data.model.PLAYER_ART_PX), m, shape = androidx.compose.ui.graphics.RectangleShape)
            else com.sonora.ui.components.LikedPlaylistCover(m, androidx.compose.ui.graphics.RectangleShape)
        },
        footPadding = 18.dp,
        band = band,
        listState = listState,
    ) {
        run {
            Text(
                "Liked Music",
                style = MaterialTheme.typography.displaySmall.copy(fontWeight = FontWeight.Bold),
                color = MaterialTheme.colorScheme.onSurface,
            )
            if (count > 0) {
                Spacer(Modifier.height(6.dp))
                Text(
                    com.sonora.i18n.Tr.f("{0} songs", count) + "  \u2022  " + formatTotalDuration(totalSeconds),
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(Modifier.height(18.dp))
                com.sonora.ui.browse.ListPlayRow(
                    enabled = true,
                    saved = false,
                    onPlay = onPlay,
                    onShuffle = onShuffle,
                    onSmartShuffle = onSmartShuffle,
                    showPause = showPause,
                    onToggle = onToggle,
                    busy = busy,
                    onSave = null,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}

/** A library's whole length the way playlist pages show it: "3d 4h 12m", "4h 12m", "12m". */
private fun formatTotalDuration(totalSeconds: Long): String {
    val days = totalSeconds / 86_400
    val hours = totalSeconds % 86_400 / 3_600
    val minutes = totalSeconds % 3_600 / 60
    return when {
        days > 0 -> "${days}d ${hours}h ${minutes}m"
        hours > 0 -> "${hours}h ${minutes}m"
        else -> "${minutes}m"
    }
}

/**
 * A playlist's hero, in the Liked page's shape: the cover across the whole
 * top, the name and counts over its fade, then every action the page has -
 * the play row, the tools and the status line - inside it.
 */
@Composable
private fun PlaylistHero(
    name: String,
    source: String,
    meta: String,
    coverUrl: String?,
    songs: List<Song>,
    buttons: @Composable () -> Unit,
    tools: @Composable (Modifier) -> Unit,
    status: (@Composable () -> Unit)?,
    band: com.sonora.ui.components.RubberBandOverscroll? = null,
    listState: androidx.compose.foundation.lazy.LazyListState? = null,
) {
    com.sonora.ui.browse.ListHero(
        cover = { m ->
            if (coverUrl != null) Artwork(coverUrl.artworkAt(com.sonora.data.model.PLAYER_ART_PX), m, shape = androidx.compose.ui.graphics.RectangleShape)
            else com.sonora.ui.components.PlaylistCover(name, songs.map { it.thumbnailUrl }, m, androidx.compose.ui.graphics.RectangleShape, named = false)
        },
        band = band,
        listState = listState,
    ) {
        run {
            Text(name, style = MaterialTheme.typography.displaySmall, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface, textAlign = com.sonora.ui.browse.LocalHeroTextAlign.current, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (source.isNotBlank()) Text(source, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = com.sonora.ui.browse.LocalHeroTextAlign.current, modifier = Modifier.padding(top = 4.dp))
            Text(meta, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = com.sonora.ui.browse.LocalHeroTextAlign.current, modifier = Modifier.padding(top = 6.dp))
            Spacer(Modifier.height(20.dp))
            buttons()
            tools(Modifier.fillMaxWidth().padding(top = 12.dp))
            if (status != null) {
                Spacer(Modifier.height(10.dp))
                status()
            }
            Spacer(Modifier.height(16.dp))
        }
    }
}

/**
 * A playlist made in the app: play, rename, delete, remove songs. Signed in,
 * it can also be saved to YouTube Music, after which it's kept in step there
 * and has a privacy and a link to share.
 */
@Composable
fun LocalPlaylistScreen(id: String, contentPadding: PaddingValues, actions: SongActions, onBack: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val playlists by LibraryStore.playlists.collectAsState()
    val signedIn by AccountStore.signedIn.collectAsState()
    val pending by PlaylistSync.pending.collectAsState()
    val playlist = playlists.firstOrNull { it.id == id }
    var renaming by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    var adding by remember { mutableStateOf(false) }
    var savingOnline by remember { mutableStateOf(false) }
    var choosingPrivacy by remember { mutableStateOf(false) }
    var privateShare by remember { mutableStateOf(false) }
    if (adding && playlist != null && playlist.spotifyId == null) AddSongsSheet(id, onDismiss = { adding = false })
    // Changes made on YouTube Music since, once this page's own have gone.
    val remoteId = playlist?.remoteId
    LaunchedEffect(id, signedIn, remoteId) {
        if (signedIn && remoteId != null) PlaylistSync.refresh(id)
    }
    if (playlist == null) {
        LaunchedEffect(Unit) { onBack() }
        return
    }
    // Tagged with the playlist, so smart shuffle can offer to keep a song it mixed in.
    val songs = remember(playlist) { playlist.songs.map { it.toSong().copy(playbackSourceId = playlist.id) } }
    // The rows' keys, worked out once per change of the list rather than on every pass over it.
    val songRowKeys = remember(songs) { songKeys(songs) }
    val search = remember(id) { com.sonora.ui.browse.PlaylistSearch() }
    val query = search.query
    val searching = search.open
    var order by remember(id) { mutableStateOf(com.sonora.ui.browse.ListOrder.RECENT) }
    var sortOpen by remember { mutableStateOf(false) }
    var moreOpen by remember { mutableStateOf(false) }
    val listState = androidx.compose.foundation.lazy.rememberLazyListState()
    val band = com.sonora.ui.components.rememberRubberBand()
    LaunchedEffect(searching, query) {
        if (searching) listState.scrollToItem(0)
    }
    val years = com.sonora.ui.browse.rememberReleaseYears(order, songs)
    val matching = remember(songs, query, order, years.takeIf { order.base == com.sonora.ui.browse.ListOrder.RELEASE }) {
        val found = songs.indices.filter { songs[it].title.contains(query.trim(), true) || songs[it].artist.contains(query.trim(), true) }
        when (order) {
            com.sonora.ui.browse.ListOrder.DEFAULT -> found
            // A Spotify list's songs carry when they were added there: newest first by that stamp.
            // A local playlist's songs join at the end: newest first is the list from the bottom up.
            com.sonora.ui.browse.ListOrder.RECENT ->
                if (playlist.spotifyId != null) found.sortedByDescending { playlist.songs[it].addedAt }
                else found.asReversed()
            com.sonora.ui.browse.ListOrder.RECENT_REVERSED ->
                if (playlist.spotifyId != null) found.sortedBy { playlist.songs[it].addedAt }
                else found
            com.sonora.ui.browse.ListOrder.A_TO_Z -> found.sortedBy { songs[it].title.lowercase() }
            com.sonora.ui.browse.ListOrder.Z_TO_A -> found.sortedByDescending { songs[it].title.lowercase() }
            else -> order.grouped(found, years) { songs[it] }
        }
    }
    val shown = matching.map(songs::get)
    val online = signedIn && playlist.synced
    if (renaming) NameDialog("Rename playlist", playlist.name, onDismiss = { renaming = false }) { LibraryStore.renamePlaylist(id, it); renaming = false }
    if (deleting) {
        // Signed out, the copy on YouTube Music can't be reached, so it's left as it is.
        val linked = signedIn && remoteId != null
        var everywhere by remember { mutableStateOf(false) }
        FloatingDialog(
            onDismissRequest = { deleting = false },
            title = { Text(com.sonora.i18n.Tr.f("Delete \"{0}\"?", playlist.name)) },
            text = {
                Column {
                    Text("The songs stay where they are; only this list goes.")
                    if (linked) {
                        Row(
                            Modifier.fillMaxWidth().padding(top = 12.dp).clip(MaterialTheme.shapes.medium).clickable { everywhere = !everywhere }.padding(vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("Also delete it on YouTube Music", color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.weight(1f))
                            com.sonora.ui.components.AppSwitch(everywhere, { everywhere = it })
                        }
                    }
                }
            },
            confirmButton = { SheetButton("Delete", tone = SheetTone.Danger, onClick = { deleting = false; LibraryStore.deletePlaylist(id, alsoOnAccount = linked && everywhere) }) },
            dismissButton = { SheetButton("Cancel", onClick = { deleting = false }, closes = true) },
        )
    }
    if (savingOnline) SaveToAccountDialog(playlist.name, onDismiss = { savingOnline = false }) { privacy ->
        savingOnline = false
        LibraryStore.saveToAccount(id, privacy)
    }
    if (choosingPrivacy) PrivacySheet(playlist.privacy, { LibraryStore.setPlaylistPrivacy(id, it) }, onDismiss = { choosingPrivacy = false })
    if (privateShare && remoteId != null) PrivateShareDialog(
        onMakePublic = {
            privateShare = false
            LibraryStore.setPlaylistPrivacy(id, PlaylistPrivacy.PUBLIC)
            com.sonora.ui.share.ListShare.sharePlaylist(context, playlist.name, remoteId, com.sonora.ui.share.ListShare.coversFor(null, songs), com.sonora.ui.share.ListShare.countLine(songs.size))
        },
        onShareAnyway = {
            privateShare = false
            com.sonora.ui.share.ListShare.sharePlaylist(context, playlist.name, remoteId, com.sonora.ui.share.ListShare.coversFor(null, songs), com.sonora.ui.share.ListShare.countLine(songs.size))
        },
        onDismiss = { privateShare = false },
    )
    // From Spotify, its Spotify link; on YouTube Music, that link; otherwise (or signed out, or not made there yet) the songs themselves.
    val share: () -> Unit = {
        val spotifyId = playlist.spotifyId
        when {
            spotifyId != null -> com.sonora.ui.share.ListShare.shareSpotify(context, playlist.name, spotifyId,
                com.sonora.ui.share.ListShare.coversFor(playlist.coverUrl, songs), com.sonora.ui.share.ListShare.countLine(songs.size))
            !signedIn || remoteId == null -> com.sonora.ui.share.ListShare.shareLocal(context, playlist.name, songs)
            playlist.privacy?.linkWorks == true -> com.sonora.ui.share.ListShare.sharePlaylist(context, playlist.name, remoteId, com.sonora.ui.share.ListShare.coversFor(null, songs), com.sonora.ui.share.ListShare.countLine(songs.size))
            else -> privateShare = true
        }
    }
    val tools: @Composable (Modifier) -> Unit = { modifier ->
        ListTools(
            songs,
            onAddSongs = if (playlist.spotifyId == null) ({ adding = true }) else null,
            onShare = null,
            modifier = modifier,
            showDownload = false,
            privacy = playlist.privacy,
            onPrivacy = null,
        )
    }

    // Where the playlist stands with YouTube Music, under its cover.
    val status: (@Composable () -> Unit)? = when {
        // A copy of a Spotify playlist: it follows Spotify, not YouTube Music.
        playlist.spotifyId != null -> ({
            Row(verticalAlignment = Alignment.CenterVertically) {
                SourceTag("Spotify", Modifier.padding(end = 8.dp))
                Text(
                    "Kept in step with your Spotify library",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        })
        !signedIn -> null
        !playlist.synced -> ({
            TextButton(onClick = { savingOnline = true }) {
                Icon(ImageVector.vectorResource(AppIcons.CloudUpload), null, Modifier.size(18.dp))
                Spacer(Modifier.width(6.dp))
                Text("Save to YouTube Music")
            }
        })
        else -> ({
            val waiting = pending.count { it.playlist == id }
            Text(
                when {
                    pending.any { it.playlist == id && it.kind == com.sonora.data.library.PlaylistEdit.Kind.CREATE } -> "Saving to YouTube Music…"
                    waiting > 0 -> com.sonora.i18n.Tr.f("On YouTube Music · {0} to send", if (waiting == 1) "1 change" else "$waiting changes")
                    else -> "On YouTube Music"
                },
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        })
    }
    // Songs picked together (long press, then Select): the bar over the top acts on them.
    val selection = com.sonora.ui.components.rememberSongSelection()
    // The Liked cover setting covers Spotify's Liked Songs too: with it on, the page is
    // covered by the newest song added there (the latest added stamp), not Spotify's heart cover.
    val pageCoverUrl = if (playlist.spotifyId == com.sonora.data.spotify.SpotifyLibrary.LIKED_ID && AppSettings.ui.collectAsState().value.likedCoverFromLatest) {
        playlist.songs.maxByOrNull { it.addedAt }?.thumbnailUrl?.takeIf { it.isNotBlank() } ?: playlist.coverUrl
    } else {
        playlist.coverUrl
    }
    // The page's background as Settings ask for it, from the playlist's cover or its first song's.
    // Songs downloaded from this playlist are kept under it in Downloads (whole, or past five one by one).
    androidx.compose.runtime.CompositionLocalProvider(LocalDownloadList provides remember(playlist.id, playlist.name, pageCoverUrl, songs) { DownloadedListInfo(playlist.id, playlist.name, "", pageCoverUrl ?: songs.firstOrNull()?.thumbnailUrl, songs.map { it.videoId }) }) {
        com.sonora.ui.browse.ListPageTint(coverUrl = pageCoverUrl ?: playlist.songs.firstOrNull()?.thumbnailUrl) {
            // The page's menu is composed inside the tint, so its sheet wears the page's colours.
            if (moreOpen) LocalListMoreSheet(playlist, songs, actions,
                onRefresh = {
                    // Reading the cookie starts the WebView engine: off the main thread.
                    if (playlist.spotifyId != null) scope.launch(kotlinx.coroutines.Dispatchers.IO) { com.sonora.ui.spotify.SpotifyConnection.checkPlaylists() }
                    else if (signedIn && remoteId != null) PlaylistSync.refresh(id)
                },
                onAddSongs = { adding = true }, onRename = { renaming = true }, onDelete = { deleting = true },
                onShare = share, onPrivacy = if (online) ({ choosingPrivacy = true }) else null, onDismiss = { moreOpen = false })
            // The page's wash is recorded for the glass buttons in its header.
            androidx.compose.runtime.CompositionLocalProvider(com.sonora.ui.components.LocalSongSelection provides selection) { com.sonora.ui.components.PageBackdropScope {
                com.sonora.ui.components.GlassPage(Modifier.fillMaxSize().dismissPlaylistSearch(search), overlay = {
                    com.sonora.ui.browse.PlaylistSearchHeader(search) {
                        val density = androidx.compose.ui.platform.LocalDensity.current
                        val heroPx = with(density) { com.sonora.ui.browse.collectionHeroHeight().roundToPx() }
                        val pastHero by remember(listState, heroPx) {
                            androidx.compose.runtime.derivedStateOf {
                                listState.firstVisibleItemIndex > 0 || listState.firstVisibleItemScrollOffset > heroPx - with(density) { 56.dp.roundToPx() }
                            }
                        }
                        val returning = com.sonora.ui.browse.rememberSearchReturn(search, listState) { i, o -> i > 0 || o > heroPx - with(density) { 56.dp.roundToPx() } }
                        val barSolid = searching || pastHero || returning
                        TopNavBar(playlist.name, barSolid, onBack) {
                            Row(Modifier.height(48.dp).then(if (barSolid) Modifier else Modifier.glass(androidx.compose.foundation.shape.CircleShape)).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                                IconButton(onClick = { if (searching) search.close() else search.open = true }) {
                                    Icon(if (searching) ImageVector.vectorResource(AppIcons.Close) else ImageVector.vectorResource(AppIcons.Search), "Search this list")
                                }
                                Box {
                                    IconButton(onClick = { sortOpen = true }) { Icon(ImageVector.vectorResource(AppIcons.Sort), "Sort") }
                                    com.sonora.ui.browse.ListSortMenu(sortOpen, order, onPick = { order = it; sortOpen = false }, onDismiss = { sortOpen = false })
                                }
                                IconButton(onClick = { moreOpen = true }) { Icon(ImageVector.vectorResource(AppIcons.MoreHoriz), "More") }
                            }
                        }
                    }
                    val selectKeys = songRowKeys
                    com.sonora.ui.components.SongSelectionBar(
                        selection,
                        rows = shown.indices.map { i -> selectKeys[matching[i]] to shown[i] },
                        onAddToQueue = { picked -> picked.forEach(actions.addToQueue) },
                        modifier = Modifier.align(Alignment.TopCenter),
                        // Out of this playlist, from the bottom up so each place still points at its song.
                        onRemove = if (playlist.spotifyId == null) ({ keys ->
                            val at = songs.indices.filter { selectKeys[it] in keys }.sortedDescending()
                            at.forEach { LibraryStore.removeFromPlaylist(id, it) }
                            com.sonora.data.Pills.done(com.sonora.i18n.Tr.f("Removed {0} from {1}", at.size, playlist.name), context)
                        }) else null,
                        removeLabel = "Remove",
                    )
                }) {
                    // The cover's blur and fade behind the songs, when Settings ask for the cover-coloured page.
                    com.sonora.ui.browse.ListPageWash()
                    var shownCount by remember { androidx.compose.runtime.mutableIntStateOf(PAGE_SIZE) }
                    val paged = shown.take(shownCount)
                    com.sonora.ui.browse.ListPageList(
                        state = listState,
                        band = band,
                        contentPadding = if (searching) PaddingValues(bottom = 16.dp) else PaddingValues(bottom = contentPadding.calculateBottomPadding()),
                        modifier = Modifier.fillMaxSize().playlistSearchResults(search),
                        searching = searching,
                        header = {
                            PlaylistHero(
                                name = playlist.name,
                                source = if (playlist.spotifyId != null) "" else if (playlist.synced) "YouTube Music" else "On this phone",
                                meta = (if (playlist.spotifyId != null) "Spotify · " else "") + com.sonora.ui.browse.playlistMeta(songs),
                                coverUrl = pageCoverUrl,
                                songs = songs,
                                buttons = {
                                    com.sonora.ui.browse.ListPlayRow(
                                        enabled = shown.isNotEmpty(),
                                        saved = false,
                                        onPlay = { actions.playAll(shown, 0, false, playlist.name) },
                                        onShuffle = { actions.playAll(shown, 0, true, playlist.name) },
                                        onSmartShuffle = { actions.smartShuffle(shown, playlist.name) },
                                        showPause = actions.queueSource == playlist.name && actions.currentVideoId != null && actions.isSounding,
                                        onToggle = if (actions.queueSource == playlist.name && actions.currentVideoId != null) actions.togglePlayPause else null,
                                        busy = actions.queueSource == playlist.name && actions.currentVideoId != null && actions.isPlaying && !actions.isSounding,
                                        onSave = if (playlist.spotifyId == null) ({ adding = true }) else null,
                                        modifier = Modifier.fillMaxWidth(),
                                        actionLabel = "Add songs",
                                    )
                                },
                                tools = tools,
                                status = if (playlist.spotifyId == null) status else null,
                                band = band,
                                listState = listState,
                            )
                        },
                    ) {
                        if (songs.isEmpty()) {
                            item {
                                MessageState(ImageVector.vectorResource(AppIcons.QueueMusic), "Nothing here yet", Modifier.padding(top = 32.dp), message = if (playlist.spotifyId != null) "Songs added in Spotify appear after the next sync." else "Add songs here, or use Add to playlist in any song's menu.")
                            }
                            return@ListPageList
                        }
                        // Keyed by the song (and which copy of it), not its place, so a row taken out pops
                        // alone and the rows below slide up rather than every row after it being redrawn.
                        if (shown.isEmpty()) item { Text(com.sonora.ui.theme.tr("No matching songs"), Modifier.padding(24.dp)) }
                        val keys = songRowKeys
                        itemsIndexed(paged, key = { i, _ -> keys[matching[i]] }, contentType = { _, _ -> "playlist-song-row" }) { i, song ->
                            SongListItem(
                                song = song,
                                onClick = { actions.playAll(shown, i, false, playlist.name) },
                                modifier = Modifier.animateItem(),
                                isCurrent = song.videoId == actions.currentVideoId,
                                isPlaying = actions.isPlaying,
                                onPlayNext = { actions.playNext(song) },
                                onAddToQueue = { actions.addToQueue(song) },
                                onRemoveFromPlaylist = if (playlist.spotifyId == null) ({ removeWithUndo(id, matching[i]) }) else null,
                                // Swipe right to add to the queue, left to take it out of the playlist.
                                onSwipeRemove = if (playlist.spotifyId == null) ({ removeWithUndo(id, matching[i]) }) else null,
                                selectKey = keys[matching[i]],
                            )
                        }
                        if (shownCount < shown.size) item(key = "playlist-more") {
                            LaunchedEffect(shownCount) {
                                kotlinx.coroutines.delay(700)
                                shownCount += PAGE_SIZE
                            }
                            Box(Modifier.fillMaxWidth().padding(20.dp), contentAlignment = Alignment.Center) {
                                com.sonora.ui.theme.AppLoading()
                            }
                        }
                    }
                }
            } }
        }
    }
}

/**
 * A playlist page's own menu, as a YouTube Music playlist's has it: the list's cover and
 * name, then what can be done with it. A Spotify copy follows Spotify, so it can't be
 * added to, renamed or deleted here.
 */
@Composable
private fun LocalListMoreSheet(
    playlist: com.sonora.data.library.LocalPlaylist,
    songs: List<com.sonora.data.model.Song>,
    actions: SongActions,
    onRefresh: () -> Unit,
    onAddSongs: () -> Unit,
    onRename: () -> Unit,
    onDelete: () -> Unit,
    onShare: () -> Unit,
    onPrivacy: (() -> Unit)? = null,
    onDismiss: () -> Unit,
) {
    val fromList = com.sonora.ui.library.LocalDownloadList.current
    val context = LocalContext.current
    val spotify = playlist.spotifyId != null
    val pinned = AppSettings.ui.collectAsState().value.pinnedPlaylists.contains(playlist.id)
    // Every song of the playlist into another playlist at once, from the same picker as one song.
    var adding by remember { mutableStateOf(false) }
    if (adding) {
        com.sonora.ui.components.AddAllToPlaylistDialog(songs, onDismiss = { adding = false; onDismiss() }, onDone = { adding = false; onDismiss() })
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
                if (playlist.coverUrl != null) Artwork(playlist.coverUrl.artworkAt(com.sonora.data.model.ROW_ART_PX), Modifier.size(56.dp))
                else com.sonora.ui.components.PlaylistCover(playlist.name, songs.map { it.thumbnailUrl }, Modifier.size(56.dp))
                Spacer(Modifier.width(14.dp))
                Column(Modifier.weight(1f)) {
                    Text(playlist.name, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text((if (spotify) "Spotify · " else "") + com.sonora.ui.share.ListShare.countLine(songs.size),
                        style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                }
            }
            androidx.compose.material3.HorizontalDivider(Modifier.padding(vertical = 6.dp), color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.4f))
        },
    ) {
        val card = com.sonora.ui.components.LocalFloatingCard.current
        val close: () -> Unit = { card?.close() ?: onDismiss() }
        Column {
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Refresh), "Refresh") { close(); onRefresh() }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.PlaylistPlay), "Play next") { close(); songs.asReversed().forEach(actions.playNext) }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.QueueMusic), "Add to queue") { close(); songs.forEach(actions.addToQueue) }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Download), "Download all") {
                close()
                com.sonora.data.tips.Tips.done(com.sonora.data.tips.Tip.DOWNLOAD)
                songs.forEach { Downloads.enqueue(context, it) }
                fromList?.keepWhole(songs)
                com.sonora.data.Pills.done(com.sonora.i18n.Tr.f("Downloading {0} songs", songs.size), context)
            }
            if (songs.isNotEmpty()) com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.PlaylistAdd), "Add all to playlist") { adding = true }
            if (!spotify) {
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Add), "Add songs") { close(); onAddSongs() }
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Edit), "Rename") { close(); onRename() }
            }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.Share), "Share") { close(); onShare() }
            val privacyTap = onPrivacy
            if (privacyTap != null) {
                com.sonora.ui.components.MenuRow(ImageVector.vectorResource((playlist.privacy ?: com.sonora.data.model.PlaylistPrivacy.PRIVATE).iconRes), (playlist.privacy ?: com.sonora.data.model.PlaylistPrivacy.PRIVATE).meaning) { close(); privacyTap() }
            }
            com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.PushPin), if (pinned) "Unpin from Library" else "Pin to the top of Library") { close(); LibraryPins.toggle(playlist.id) }
            if (!spotify) com.sonora.ui.components.MenuRow(ImageVector.vectorResource(AppIcons.DeleteOutline), "Delete") { close(); onDelete() }
            Spacer(Modifier.height(8.dp))
        }
    }
}

/** A key for each of [songs] that stays with the song when others are taken out or put back. */
internal fun songKeys(songs: List<com.sonora.data.model.Song>): List<String> {
    val seen = HashMap<String, Int>()
    return songs.map { s ->
        val copy = seen.merge(s.videoId, 1, Int::plus)!!
        "${s.videoId}#$copy"
    }
}

/** Takes the song at [index] out of playlist [id], with a few seconds to Undo it. */
private fun removeWithUndo(id: String, index: Int) {
    val removed = LibraryStore.removeUndoably(id, index) ?: return
    com.sonora.data.Pills.withAction(com.sonora.i18n.Tr.f("Removed \"{0}\"", removed.song.title), "Undo") { LibraryStore.undoRemove(removed) }
}
