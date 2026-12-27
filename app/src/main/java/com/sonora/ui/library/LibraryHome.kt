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

/** Where Library's tiles lead. */
class LibraryNav(
    val downloads: () -> Unit,
    val local: () -> Unit,
    val replay: () -> Unit,
    val settings: () -> Unit,
    val liked: () -> Unit,
    val playlist: (String) -> Unit,
    val browse: (String) -> Unit,
    val server: () -> Unit,
    val radio: () -> Unit,
    /** The music in the Telegram chats picked. */
    val telegram: () -> Unit = {},
    val together: () -> Unit = {},
    val importPlaylist: () -> Unit = {},
    val wrapped: () -> Unit = {},
    val history: () -> Unit = {},
    /** An album or playlist downloaded as a whole, by its id. */
    val downloaded: (String) -> Unit = {},
    /** A smart playlist, by its id. */
    val smart: (String) -> Unit = {},
    /** Making a new smart playlist. */
    val newSmart: () -> Unit = {},
    /** The podcast library: shows subscribed to, new episodes, in progress and played. */
    val podcasts: () -> Unit = {},
    /** The listener's profile: their habits and where the recommendation engine stands. */
    val profile: () -> Unit = {},
)

private data class LibraryPlaylistRow(
    val key: String, val title: String, val subtitle: String, val url: String?,
    val local: com.sonora.data.library.LocalPlaylist? = null,
    /** What it's pinned by: a local playlist's id, or its YouTube Music browse id. */
    val pin: String,
    /** Where it lives: "Spotify", "YouTube Music" or "On this phone". */
    val source: String,
    /** How often its songs were played; only known for the ones kept here. */
    val plays: Int = 0,
    val onClick: () -> Unit,
)

/** Liked Music's own colour (the purple of its cover), for the page behind it. */
internal val LIKED_SEED = com.sonora.ui.theme.SonoraColors.LikedSeed

/** YouTube Music's Liked Music playlist, by its browse id ("VLLM") or playlist id ("LM"). */
internal fun isYouTubeLikes(browseId: String?): Boolean = browseId == "VLLM" || browseId == "LM"

/** Pinning playlists to the top of Library. */
internal object LibraryPins {
    fun pinned(key: String) = key in AppSettings.ui.value.pinnedPlaylists
    /** As many as the row on Library shows. */
    const val MAX = 5

    fun toggle(key: String) {
        val after = toggled(AppSettings.ui.value.pinnedPlaylists, key, ::inLibrary)
        if (after == null) {
            com.sonora.data.Pills.info(com.sonora.i18n.Tr.f("Up to {0} playlists can be pinned. Unpin one first", MAX))
            return
        }
        AppSettings.updateUi { ui -> ui.copy(pinnedPlaylists = after) }
    }

    /**
     * [pins] with [key] pinned or unpinned; null when it can't be pinned, [MAX] being pinned
     * already. Only pins still in the library ([present]) count toward that: a deleted playlist,
     * or a list taken out of the library, kept its pin, which no row showed and none could
     * unpin, so Library said "Unpin one first" with fewer than [MAX] pinned in sight. Those
     * are let go of when room is needed; until then they stay, so a YouTube Music playlist
     * that's out of sight while signed out is pinned again on signing back in.
     */
    internal fun toggled(pins: List<String>, key: String, present: (String) -> Boolean): List<String>? {
        if (key in pins) return pins - key
        if (pins.size < MAX) return pins + key
        val live = pins.filter(present)
        return if (live.size >= MAX) null else live + key
    }

    /** Whether a pin still names something in the library: a playlist here, a saved list, or one of the account's. */
    private fun inLibrary(key: String): Boolean =
        LibraryStore.playlist(key) != null ||
                LibraryStore.savedLists.value.any { it.browseId == key } ||
                com.sonora.data.library.LibraryCache.playlists.value.any { it.browseId == key }
}

private const val YT_PLAYLISTS = "library:ytPlaylists"

/** Wide enough that two and a bit show across a phone, as in the other music apps. */
private val TILE_WIDTH = 168.dp
private val ARTIST_TILE_WIDTH = 104.dp

/**
 * Every playlist in Library, the pinned ones first in the order they were pinned,
 * then those made on Spotify, those on YouTube Music and those only on this phone.
 */
@Composable
private fun rememberPlaylistRows(nav: LibraryNav): List<LibraryPlaylistRow> {
    val records by History.records.collectAsState()
    val playlists by LibraryStore.playlists.collectAsState()
    val downloadEntries by Downloads.entries.collectAsState()
    val hearted by LibraryStore.savedLists.collectAsState()
    val signedIn by AccountStore.signedIn.collectAsState()
    val pinned = AppSettings.ui.collectAsState().value.pinnedPlaylists
    val cachedPlaylists by com.sonora.data.library.LibraryCache.playlists.collectAsState()
    val spotifyConnected by com.sonora.ui.spotify.SpotifyConnection.connected.collectAsState()
    // One linked to a playlist here is listed once, as that one.
    val ytPlaylists = if (signedIn) remember(cachedPlaylists, playlists) { PlaylistLinks.unlinked(cachedPlaylists, playlists) } else emptyList()
    // Counted over the whole history, so off the main thread and kept as Home keeps its own
    // (see HomeDerived): coming back to Library shows the last count at once.
    val playCounts = com.sonora.ui.home.rememberHomeDerived("library:plays", records, initial = emptyMap<String, Int>()) {
        records.groupingBy { it.videoId }.eachCount()
    }
    // Kept until what they're made from changes: made afresh on every recomposition of Library
    // (a swipe between its faces, a refresh), each row a new one, so everything sorted or
    // filtered from them below was worked out again each time too.
    return remember(playlists, downloadEntries, hearted, ytPlaylists, pinned, playCounts, spotifyConnected, nav) {
        playlistRows(nav, playlists, downloadEntries, hearted, ytPlaylists, pinned, playCounts, spotifyConnected)
    }
}

private fun playlistRows(
    nav: LibraryNav,
    playlists: List<com.sonora.data.library.LocalPlaylist>,
    downloadEntries: Map<String, com.sonora.data.download.DownloadEntry>,
    hearted: List<com.sonora.data.library.SavedList>,
    ytPlaylists: List<ShelfItem>,
    pinned: List<String>,
    playCounts: Map<String, Int>,
    spotifyConnected: Boolean,
): List<LibraryPlaylistRow> {
    val rows = mutableListOf<LibraryPlaylistRow>()
    for (p in playlists.filterNot { isYouTubeLikes(it.remoteId) || isYouTubeLikes(it.id) }) {
        val source = when {
            p.spotifyId != null && spotifyConnected -> "Spotify"
            p.spotifyId == null && p.synced -> "YouTube Music"
            else -> "On this phone"
        }
        val saved = p.songs.count { downloadEntries[it.videoId]?.state == DownloadState.DONE }
        rows += LibraryPlaylistRow(p.id, p.name,
            (if (p.songs.size == 1) "1 song" else com.sonora.i18n.Tr.f("{0} songs", p.songs.size)) + if (saved > 0) com.sonora.i18n.Tr.f(" · {0} downloaded", saved) else "",
            p.coverUrl, p, pin = p.id, source = source,
            plays = p.songs.sumOf { playCounts[it.videoId] ?: 0 }, onClick = { nav.playlist(p.id) })
    }
    // YouTube Music's own Liked Music is the app's Liked tile (which opens it too), so it isn't listed twice.
    for (h in hearted.filterNot { isYouTubeLikes(it.browseId) }) {
        rows += LibraryPlaylistRow("saved:${h.browseId}", h.title, h.subtitle, h.thumbnailUrl, pin = h.browseId, source = "YouTube Music", onClick = { nav.browse(h.browseId) })
    }
    for (p in ytPlaylists.filter { p -> hearted.none { it.browseId == p.browseId } && !isYouTubeLikes(p.browseId) }) {
        val browseId = p.browseId ?: continue
        rows += LibraryPlaylistRow("yt:$browseId", p.title, p.subtitle, p.thumbnailUrl, pin = browseId, source = "YouTube Music", onClick = { nav.browse(browseId) })
    }
    val order = listOf("Spotify", "YouTube Music", "On this phone")
    val pinnedRows = pinned.mapNotNull { key -> rows.firstOrNull { it.pin == key } }
    return pinnedRows + rows.filter { it !in pinnedRows }.sortedBy { order.indexOf(it.source) }
}

@Composable
fun LibraryScreen(contentPadding: PaddingValues, actions: SongActions, nav: LibraryNav) {
    val liked by LibraryStore.liked.collectAsState()
    val finished by Downloads.done.collectAsState(Downloads.doneNow())
    val signedIn by AccountStore.signedIn.collectAsState()
    val account by AccountStore.account.collectAsState()
    val libraryUi by AppSettings.ui.collectAsState()
    LaunchedEffect(signedIn, account?.email) {
        if (signedIn) runCatching { MusicRepository.libraryPlaylists() }
    }
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    // The mark at the top shows only for a pull: started from the button further down the
    // page, it sat over the tiles while the button showed its own spinner.
    var pulled by remember { mutableStateOf(false) }
    // Playlists made on YouTube Music since, and changes to linked ones both ways.
    val refresh: () -> Unit = {
        if (!refreshing) {
            refreshing = true
            scope.launch {
                try {
                    val sync = PlaylistSync.refresh()
                    runCatching { MusicRepository.libraryPlaylists() }.onFailure {
                        if (it is kotlinx.coroutines.CancellationException) throw it
                        com.sonora.data.Pills.error(
                            if (it is com.sonora.data.LibrarySignedOut) "YouTube Music says this phone isn't signed in. Sign in again from Settings"
                            else "Couldn't refresh your YouTube Music playlists",
                            context,
                        )
                    }
                    sync.join()
                } finally {
                    refreshing = false
                    pulled = false
                }
            }
        }
    }
    var naming by remember { mutableStateOf(false) }
    if (naming) NewPlaylistDialog(signedIn, onDismiss = { naming = false }) { name, privacy -> naming = false; nav.playlist(LibraryStore.createPlaylist(name, privacy = privacy)) }
    // The page's faces: the page itself, its playlists, its artists, its smart playlists, and Spotify's own.
    var tab by remember { mutableStateOf(0) }
    // A tapped pill speaks for the switch until the pager settles: the highlight is
    // the tap's target while a tap's ride runs, and the pager's own page otherwise,
    // so a drag never moves the highlight before the page itself has changed.
    var tappedTab by remember { mutableStateOf<Int?>(null) }
    val spotifyOn by com.sonora.ui.spotify.SpotifyConnection.connected.collectAsState()
    val spotifySync by com.sonora.data.spotify.SpotifySync.status.collectAsState()
    // Opening Spotify's face asks Spotify what changed, behind the list already here.
    LaunchedEffect(tab, spotifyOn) {
        if (tab == 4 && spotifyOn) kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
            com.sonora.ui.spotify.SpotifyConnection.checkPlaylists()
        }
    }
    val doneCount = finished.size
    // How many songs the phone itself holds, for the On this phone tile: read
    // while the permission is there (without it the count can't be known, and
    // the tile keeps its plain label). Follows the Local music settings, so
    // the count matches the page the tile opens.
    val librarySettings by AppSettings.library.collectAsState()
    // Every audio file, or the one folder picked instead.
    val localGranted = com.sonora.data.local.LocalMusic.canRead(context, librarySettings)
    // Seeded from the last scan's count, so a return visit paints the number
    // at once; the scan below still runs and only moves it if it changed.
    var localCount by remember { mutableStateOf(if (localGranted) com.sonora.data.local.LocalMusic.cachedCount(librarySettings) else null) }
    LaunchedEffect(librarySettings.localTree, librarySettings.localFolder, librarySettings.filterNonMusic) {
        localCount = if (localGranted) {
            runCatching { com.sonora.data.local.LocalMusic.count(context, librarySettings) }.getOrNull() ?: localCount
        } else {
            null
        }
    }
    // One scroll state per face, so each face keeps its place while the faces swipe.
    val libraryListState = androidx.compose.foundation.lazy.rememberLazyListState()
    val playlistsListState = androidx.compose.foundation.lazy.rememberLazyListState()
    val spotifyListState = androidx.compose.foundation.lazy.rememberLazyListState()
    val artistsListState = androidx.compose.foundation.lazy.rememberLazyListState()
    val smartListState = androidx.compose.foundation.lazy.rememberLazyListState()
    // The faces live in a pager: a swipe turns between them, and the pills animate to them.
    val switchState = androidx.compose.foundation.lazy.rememberLazyListState()
    val pagerState = androidx.compose.foundation.pager.rememberPagerState(initialPage = tab) { 5 }
    LaunchedEffect(pagerState) { androidx.compose.runtime.snapshotFlow { pagerState.currentPage }.collect { tab = it } }
    val still = libraryUi.reduceAnimation
    // Fingers on the page, counted before anything in it sees them: nothing below settles
    // the faces, or changes the pill, while one is down.
    var fingers by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    // The faces always come to rest on one. A shelf (a sideways list in a face) hands the
    // pager a settle when its own fling stops, and that settle walks a fixed distance: when
    // it lands while another finger is pulling the faces along, the two add up off a face,
    // and the pull's own settle is dropped because one was still running. Whatever leaves
    // them between two faces with no finger down and nothing moving them, they are settled
    // here, to the nearer face.
    LaunchedEffect(pagerState, still) {
        androidx.compose.runtime.snapshotFlow {
            fingers == 0 && !pagerState.isScrollInProgress && kotlin.math.abs(pagerState.currentPageOffsetFraction) > LOOSE_FACE
        }.collect { loose ->
            if (!loose) return@collect
            // A few frames for a settle already on its way (the pager's own fling starts a frame after the finger lifts).
            repeat(3) { androidx.compose.runtime.withFrameNanos { } }
            if (fingers != 0 || pagerState.isScrollInProgress || kotlin.math.abs(pagerState.currentPageOffsetFraction) <= LOOSE_FACE) return@collect
            try {
                if (still) pagerState.scrollToPage(pagerState.currentPage)
                else pagerState.animateScrollToPage(pagerState.currentPage, animationSpec = androidx.compose.animation.core.spring(stiffness = androidx.compose.animation.core.Spring.StiffnessMediumLow))
            } catch (e: kotlinx.coroutines.CancellationException) {
                // A finger took the faces meanwhile; its own settle follows. Only this effect ending ends the watch.
                if (!kotlinx.coroutines.currentCoroutineContext().isActive) throw e
            }
        }
    }
    // The face the pill's buttons are for. A tap on the switch decides at once; a swipe only
    // once the finger is off and the faces are heading for (or resting on) a face, so the
    // buttons change once per switch rather than each time a finger rocks across the middle.
    var pillFace by remember { mutableStateOf(tab) }
    LaunchedEffect(pagerState) {
        androidx.compose.runtime.snapshotFlow {
            when {
                fingers > 0 -> null
                tappedTab != null -> tappedTab
                pagerState.isScrollInProgress -> pagerState.targetPage
                kotlin.math.abs(pagerState.currentPageOffsetFraction) > LOOSE_FACE -> null
                else -> pagerState.currentPage
            }
        }.collect { if (it != null) pillFace = it }
    }
    // "Show all" opens no page of its own any more: it turns to the Playlists face, from the top.
    val showAllPlaylists: () -> Unit = { scope.launch { pagerState.animateScrollToPage(1, animationSpec = androidx.compose.animation.core.tween(450, easing = androidx.compose.animation.core.FastOutSlowInEasing)); playlistsListState.scrollToItem(0) } }
    val showAllArtists: () -> Unit = { scope.launch { pagerState.scrollToPage(2); artistsListState.scrollToItem(0) } }
    val rows = rememberPlaylistRows(nav)
    var spotifyOrder by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(PlaylistOrder.LIBRARY) }
    var spotifySorting by remember { mutableStateOf(false) }
    val spotifyRows = remember(rows) { rows.filter { it.source == "Spotify" } }
    var playlistsOrder by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(PlaylistOrder.LIBRARY) }
    var playlistsSorting by remember { mutableStateOf(false) }
    var smartOrder by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(SmartOrder.NEWEST) }
    var smartSorting by remember { mutableStateOf(false) }
    val allRows = remember(rows) { rows.filter { it.source != "Spotify" } }
    val shownPlaylists = remember(allRows, playlistsOrder, libraryUi.pinnedPlaylists) {
        val pinned = allRows.filter { it.pin in libraryUi.pinnedPlaylists }
        pinned + playlistsOrder.sort(allRows.filter { it !in pinned })
    }
    val ytmSync by YtmSync.status.collectAsState()
    val records by History.records.collectAsState()
    val followed by com.sonora.data.releases.NewReleases.followed.collectAsState()
    // Your Artists: the followed ones, newest follow first.
    val followedArtists = remember(followed) { followed.sortedByDescending { it.followedAt } }
    val smartPlaylists by LibraryStore.smartPlaylists.collectAsState()
    val shownSmart = remember(smartPlaylists, smartOrder) { smartOrder.sort(smartPlaylists) }
    // Library's Recently played shelf: the merged history — this app's
    // own listens and the ones synced in from the account together, each
    // track once, latest first.
    val recentSongs = remember(records) { History.recents(records, 12) }
    LaunchedEffect(tab) { if (tab == 1) YtmSync.check(); if (tab == 2) com.sonora.data.releases.ArtistSync.sync() }
    // In the list, which sources show all their playlists rather than the first few.
    val openGroups = remember { androidx.compose.runtime.mutableStateMapOf<String, Boolean>() }
    // The pinned ones, then the most played; Show all has the rest. Spotify's have their own
    // page (the Spotify row above), so they show here only when pinned.
    val shownRows = remember(rows, libraryUi.pinnedPlaylists) { rows.filter { it.source != "Spotify" || it.pin in libraryUi.pinnedPlaylists } }
    val top = remember(shownRows, libraryUi.pinnedPlaylists) {
        val pinned = shownRows.filter { it.pin in libraryUi.pinnedPlaylists }
        (pinned + shownRows.filter { it !in pinned }.sortedByDescending { it.plays }).take(5)
    }

    // History and the account side by side in the tab pill. On the playlists, smart and Spotify
    // faces it sorts instead, as on their old pages; the button crossfades as the face changes.
    val tabPill = com.sonora.ui.components.rememberTabPill(key = if (pillFace == 1 || pillFace == 3 || pillFace == 4) "sort" else "history") {
        when (pillFace) {
            1 -> SortPill(playlistsOrder, playlistsSorting, { playlistsSorting = it }, { playlistsOrder = it })
            3 -> SmartSortPill(smartOrder, smartSorting, { smartSorting = it }, { smartOrder = it })
            4 -> SortPill(spotifyOrder, spotifySorting, { spotifySorting = it }, { spotifyOrder = it })
            else -> IconButton(onClick = nav.history) { Icon(ImageVector.vectorResource(AppIcons.History), "Listening history") }
        }
    }

    // One row above the swiping faces: the faces' pills in a glass capsule on the left, the actions in theirs on the right.
    val header: @Composable () -> Unit = {
        Row(
            Modifier.windowInsetsPadding(WindowInsets.statusBars).fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // The faces' pills, in a glass capsule matching the actions'.
            Row(
                Modifier.weight(1f).height(48.dp).glass(androidx.compose.foundation.shape.CircleShape),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // The switch's highlight: a tap's target while that tap's ride runs, the
                // pager's own page the rest of the time — a tap lights its pill at once
                // without stopping at the faces between, and a drag moves nothing
                // until the page itself has changed.
                // A tap's ride: the neighbouring face slides; anything farther jumps
                // straight there, so a heavy phone drops no frames crossing the faces
                // between, and the pill and the page land together.
                LibrarySwitch(tappedTab ?: tab, switchState, {
                    tappedTab = it
                    scope.launch {
                        try {
                            if (still || kotlin.math.abs(it - pagerState.currentPage) > 1) pagerState.scrollToPage(it)
                            else pagerState.animateScrollToPage(it, animationSpec = androidx.compose.animation.core.tween(450, easing = androidx.compose.animation.core.FastOutSlowInEasing))
                        } finally {
                            if (tappedTab == it) tappedTab = null
                        }
                    }
                })
            }
            Spacer(Modifier.width(10.dp))
            // History (or sorting) and the account: the tab pill's room.
            com.sonora.ui.components.TabPillSlot(tabPill, nav.settings, buttons = 1)
        }
    }

    // The faces run full-bleed under the transparent header; their content starts below it.
    val facePadding = PaddingValues(
        start = contentPadding.calculateStartPadding(androidx.compose.ui.unit.LayoutDirection.Ltr),
        end = contentPadding.calculateEndPadding(androidx.compose.ui.unit.LayoutDirection.Ltr),
        top = with(androidx.compose.ui.platform.LocalDensity.current) { WindowInsets.statusBars.getTop(this).toDp() } + 70.dp,
        bottom = contentPadding.calculateBottomPadding(),
    )

    val libraryFace: @Composable () -> Unit = { LazyColumn(state = libraryListState, contentPadding = facePadding, modifier = Modifier.fillMaxSize()) {
        item {
            val server by Subsonic.server.collectAsState()
            val telegram by com.sonora.data.telegram.Telegram.state.collectAsState()
            val telegramSongs = com.sonora.data.telegram.Telegram.library.collectAsState().value.tracks.size
            val room by com.sonora.data.together.Together.room.collectAsState()
            val podcastShows by com.sonora.data.podcasts.Podcasts.subscriptions.collectAsState()
            // Live stations are on the Radio tab; with that tab turned off, they're reached from here.
            val radioTab = libraryUi.radioTab
            val likedCovers = remember(liked) { liked.take(3).mapNotNull { it.thumbnailUrl?.takeIf(String::isNotBlank) } }
            val downloadCovers = remember(finished) { finished.sortedByDescending { it.addedAt }.take(3).mapNotNull { it.song.thumbnailUrl?.takeIf(String::isNotBlank) } }
            val others = listOfNotNull(
                LibraryShortcut(ImageVector.vectorResource(AppIcons.LibraryMusic), "On this phone", localCount?.takeIf { it > 0 }?.let(::songCount) ?: "Local files", nav.local),
                LibraryShortcut(ImageVector.vectorResource(AppIcons.History), "Replay", "Your top songs", nav.replay),
                LibraryShortcut(ImageVector.vectorResource(AppIcons.Equalizer), "Wrapped", "Your story", nav.wrapped),
                LibraryShortcut(ImageVector.vectorResource(AppIcons.Person), "Your listening", "Habits and picks", nav.profile),
                LibraryShortcut(
                    ImageVector.vectorResource(AppIcons.Dns), "Music server",
                    server?.let { it.url.substringAfter("://").trimEnd('/') } ?: "Your own server",
                    nav.server,
                ),
                // Telegram, where the app has it (not on a phone it can't run on).
                if (telegram == com.sonora.data.telegram.TelegramState.Unavailable) null else LibraryShortcut(
                    ImageVector.vectorResource(AppIcons.Send), "Telegram",
                    if (telegramSongs > 0) songCount(telegramSongs) else com.sonora.i18n.Tr.t("Music in your chats"),
                    nav.telegram,
                ),
                LibraryShortcut(
                    ImageVector.vectorResource(AppIcons.Groups), "Listen together",
                    room?.let { if (it.hosting) com.sonora.i18n.Tr.f("Your room · {0} in", it.members.size) else com.sonora.i18n.Tr.f("In {0}'s room", it.hostName ?: com.sonora.i18n.Tr.t("a friend")) }
                        ?: com.sonora.i18n.Tr.t("With friends"),
                    nav.together,
                ),
                LibraryShortcut(
                    ImageVector.vectorResource(AppIcons.Podcasts), "Podcasts",
                    if (podcastShows.isEmpty()) com.sonora.i18n.Tr.t("Your shows") else showCount(podcastShows.size),
                    nav.podcasts,
                ),
                if (radioTab) null else LibraryShortcut(ImageVector.vectorResource(AppIcons.Radio), "Radio", "Live stations", nav.radio),
            )
            LibraryShortcuts(
                liked = LibraryShortcut(ImageVector.vectorResource(AppIcons.Favorite), "Liked Music", if (liked.isEmpty()) "Songs you like" else songCount(liked.size), nav.liked),
                likedCovers = likedCovers,
                downloads = LibraryShortcut(ImageVector.vectorResource(AppIcons.Download), "Downloads", if (doneCount == 0) "Offline songs" else songCount(doneCount), nav.downloads),
                downloadCovers = downloadCovers,
                others = others,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
            )
        }
        if (recentSongs.isNotEmpty()) {
            item(key = "recent-head") {
                SectionHeader("Recently played", action = {
                    TextButton(onClick = nav.history) { Text("Show all", style = MaterialTheme.typography.labelLarge) }
                })
            }
            item(key = "recent-row") {
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 10.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                ) {
                    itemsIndexed(recentSongs, key = { _, song -> song.videoId }, contentType = { _, _ -> "recent-tile" }) { _, song ->
                        RecentTile(song, Modifier.width(TILE_WIDTH).animateItem(), current = song.videoId == actions.currentVideoId, playing = actions.isPlaying) {
                            // Its radio after it, not the songs that happened to be played around it.
                            actions.playSong(song, "Recently played")
                        }
                    }
                }
            }
        }
        item {
            SectionHeader("Playlists", action = {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (signedIn) {
                        IconButton(onClick = { pulled = false; refresh() }, enabled = !refreshing) {
                            if (refreshing) androidx.compose.material3.CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                            else Icon(ImageVector.vectorResource(AppIcons.Refresh), "Refresh YouTube Music playlists", Modifier.size(20.dp))
                        }
                    }
                    TextButton(onClick = showAllPlaylists) { Text(if (libraryUi.playlistList) "View all" else "Show all", style = MaterialTheme.typography.labelLarge) }
                }
            })
        }
        // No playlists yet, from anywhere: where to bring some over from, rather than an empty row.
        if (rows.isEmpty() && !ytmSync.running) item(key = "playlists-import") {
            ActionLine(null, "Import a playlist", "From a Spotify or YouTube Music link", onClick = nav.importPlaylist, picture = {
                androidx.compose.foundation.Image(androidx.compose.ui.res.painterResource(com.sonora.R.drawable.ic_spotify), null, Modifier.size(30.dp))
            })
        }
        if (libraryUi.playlistList) {
            // The list, as Library had it before the tiles: the pinned ones and each
            // source's own, five of each until "Show more".
            playlistGroups(shownRows, libraryUi.pinnedPlaylists).forEach { (group, inGroup) ->
                item(key = "group:$group") { GroupLabel(group) }
                val open = group == PINNED || openGroups[group] == true
                val visible = if (open) inGroup else inGroup.take(LIST_FOLD)
                items(visible, key = { "$group:${it.key}" }, contentType = { "playlist-line" }) { row -> PlaylistLine(row, Modifier.animateItem()) }
                if (group != PINNED && inGroup.size > LIST_FOLD) item(key = "fold:$group") {
                    TextButton(onClick = { openGroups[group] = !open }, modifier = Modifier.fillMaxWidth()) {
                        Text(if (open) "Show less" else com.sonora.i18n.Tr.f("Show more ({0})", inGroup.size - LIST_FOLD))
                    }
                }
            }
        } else item(key = "playlist-tiles") {
            LazyRow(
                contentPadding = PaddingValues(horizontal = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
            ) {
                itemsIndexed(top, key = { _, it -> it.key }, contentType = { _, _ -> "playlist-tile" }) { _, row -> PlaylistTile(row, Modifier.width(TILE_WIDTH).animateItem()) }
            }
        }
        item(key = "smart-playlists") { SmartPlaylistsRow(nav.smart, nav.newSmart, TILE_WIDTH) }
        if (followedArtists.isNotEmpty()) {
            item(key = "artists-head") {
                SectionHeader("Artists", action = {
                    TextButton(onClick = showAllArtists) { Text("Show all", style = MaterialTheme.typography.labelLarge) }
                })
            }
            item(key = "artists-row") {
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 10.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                ) {
                    items(followedArtists, key = { it.browseId }, contentType = { "artist-tile" }) { artist ->
                        ArtistTile(artist, Modifier.width(ARTIST_TILE_WIDTH).animateItem()) { nav.browse(artist.browseId) }
                    }
                }
            }
        }
    } }

    val playlistsFace: @Composable () -> Unit = { LazyColumn(state = playlistsListState, contentPadding = facePadding, modifier = Modifier.fillMaxSize()) {
        // YouTube Music's sync pill, general here: the whole check, as Spotify's face carries its own.
        item(key = "tab-yt-sync") { YtmSyncPill(ytmSync) }
        if (signedIn && !ytmSync.running) {
            val ytRows = shownPlaylists.count { it.source == "YouTube Music" }
            val signedOut = ytmSync.error?.contains("signed in") == true
            val problem = when {
                signedOut -> ytmSync.error
                ytRows == 0 && ytmSync.lastSynced > 0 && ytmSync.error == null -> "No YouTube Music playlists were found on this account."
                else -> null
            }
            if (problem != null) item(key = "tab-yt-problem") {
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp).clip(AppShapes.medium)
                        .background(MaterialTheme.colorScheme.surfaceContainerHigh).padding(start = 16.dp, top = 6.dp, bottom = 6.dp, end = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(problem, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                    androidx.compose.material3.TextButton(onClick = {
                        if (signedOut) nav.settings() else YtmSync.check(force = true)
                    }) { Text(if (signedOut) "Settings" else "Try again") }
                }
            }
        }
        if (libraryUi.playlistList) {
            item(key = "tab-new") { ActionLine(ImageVector.vectorResource(AppIcons.Add), "New playlist", if (signedIn) "Here and on YouTube Music" else "On this phone") { naming = true } }
            item(key = "tab-liked") { ActionLine(ImageVector.vectorResource(AppIcons.Favorite), "Liked songs", com.sonora.i18n.Tr.f("{0} songs", liked.size), onClick = nav.liked) }
            items(shownPlaylists, key = { it.key }) { row -> PlaylistLine(row, Modifier.animateItem()) }
        } else {
            item(key = "tab-tiles-head") {
                Row(Modifier.padding(horizontal = 10.dp, vertical = 5.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    NewPlaylistTile(signedIn, { naming = true }, Modifier.weight(1f))
                    LikedTile(liked.size, nav.liked, Modifier.weight(1f))
                }
            }
            itemsIndexed(shownPlaylists.chunked(2), key = { _, it -> it.first().key }) { _, pair ->
                Row(Modifier.animateItem().padding(horizontal = 10.dp, vertical = 5.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    pair.forEach { row -> PlaylistTile(row, Modifier.weight(1f)) }
                    if (pair.size == 1) Box(Modifier.weight(1f))
                }
            }
        }
    } }

    val spotifyFace: @Composable () -> Unit = { LazyColumn(state = spotifyListState, contentPadding = facePadding, modifier = Modifier.fillMaxSize()) {
        if (!spotifyOn) item(key = "spotify-connect") {
            Column(Modifier.fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp)) {
                androidx.compose.foundation.Image(androidx.compose.ui.res.painterResource(com.sonora.R.drawable.ic_spotify), null, Modifier.size(72.dp))
                Text(
                    "Connect Spotify to bring your playlists here, or import one from a link.",
                    style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                )
                androidx.compose.material3.Button(onClick = nav.importPlaylist) { Text("Connect or import") }
            }
        } else {
            item(key = "spotify-sync") { com.sonora.ui.spotify.SpotifySyncPill(spotifySync) }
            // Under the sync pill: bringing a playlist over from a link.
            if (libraryUi.playlistList) item(key = "spotify-import") {
                ActionLine(null, "Import a playlist", "From a Spotify or YouTube Music link", onClick = nav.importPlaylist, picture = {
                    androidx.compose.foundation.Image(androidx.compose.ui.res.painterResource(com.sonora.R.drawable.ic_spotify), null, Modifier.size(30.dp))
                })
            }
            val pinnedSpotify = spotifyRows.filter { it.pin in libraryUi.pinnedPlaylists }
            val shownSpotify = pinnedSpotify + spotifyOrder.sort(spotifyRows.filter { it !in pinnedSpotify })
            if (shownSpotify.isEmpty()) item(key = "spotify-waiting") {
                Text(
                    "Your Spotify playlists appear here after the next sync.",
                    Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 24.dp),
                    style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                )
            }
            if (libraryUi.playlistList) {
                items(shownSpotify, key = { it.key }) { row -> PlaylistLine(row, Modifier.animateItem()) }
            } else {
                // The import card is the grid's first cell, flowing with the playlists.
                val cells = listOf<LibraryPlaylistRow?>(null) + shownSpotify
                items(cells.chunked(2), key = { it.first()?.key ?: "spotify-import" }) { pair ->
                    Row(Modifier.animateItem().padding(horizontal = 10.dp, vertical = 5.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        pair.forEach { row ->
                            if (row == null) {
                                ActionTile("Import Spotify", "From a playlist link", nav.importPlaylist, Modifier.weight(1f)) {
                                    androidx.compose.foundation.Image(androidx.compose.ui.res.painterResource(com.sonora.R.drawable.ic_spotify), null, Modifier.size(64.dp))
                                }
                            } else {
                                PlaylistTile(row, Modifier.weight(1f))
                            }
                        }
                        if (pair.size == 1) Box(Modifier.weight(1f))
                    }
                }
            }
        }
    } }

    val smartFace: @Composable () -> Unit = { LazyColumn(state = smartListState, contentPadding = facePadding, modifier = Modifier.fillMaxSize()) {
        item(key = "smart-head") {
            Row(Modifier.padding(horizontal = 10.dp, vertical = 5.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                SmartTile("New smart playlist", "Fills itself from rules", nav.newSmart, Modifier.weight(1f), icon = ImageVector.vectorResource(AppIcons.Add))
                val first = shownSmart.firstOrNull()
                if (first != null) SmartTile(first.name, smartSummary(first.rules), { nav.smart(first.id) }, Modifier.weight(1f)) else Box(Modifier.weight(1f))
            }
        }
        if (shownSmart.isEmpty()) item(key = "smart-empty") {
            Text(
                "Smart playlists fill themselves from rules: what's on repeat, favourites you haven't played in a while, what's new to you. They change as you listen.",
                Modifier.padding(horizontal = 20.dp, vertical = 12.dp),
                style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        items(shownSmart.drop(1).chunked(2), key = { it.first().id }) { pair ->
            Row(Modifier.animateItem().padding(horizontal = 10.dp, vertical = 5.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                pair.forEach { p -> SmartTile(p.name, smartSummary(p.rules), { nav.smart(p.id) }, Modifier.weight(1f)) }
                if (pair.size == 1) Box(Modifier.weight(1f))
            }
        }
    } }

    val artistsFace: @Composable () -> Unit = { LazyColumn(state = artistsListState, contentPadding = facePadding, modifier = Modifier.fillMaxSize()) {
        if (followedArtists.isEmpty()) {
            item(key = "artists-empty") {
                Text("Artists you follow will appear here — follow one from its page.", Modifier.padding(24.dp), style = MaterialTheme.typography.bodyLarge)
            }
        } else {
            items(followedArtists.chunked(3), key = { it.first().browseId }) { pair ->
                Row(Modifier.animateItem().padding(horizontal = 10.dp, vertical = 5.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    pair.forEach { artist -> ArtistTile(artist, Modifier.weight(1f)) { nav.browse(artist.browseId) } }
                    for (rest in pair.size until 3) Box(Modifier.weight(1f))
                }
            }
        }
    } }

    // Behind the faces, each washed face's cover colours, sliding with its face. They sit
    // behind the pull to refresh too, so pulling the page down opens no plain band above it.
    // Composed from the start, so the covers are read as Library opens, not when a face first shows.
    val washes: @Composable () -> Unit = {
        FaceWash(1, pagerState) { TabWash(1, shownPlaylists, playlistsListState, still) }
        if (spotifyOn) FaceWash(4, pagerState) { TabWash(4, spotifyRows, spotifyListState, still) }
    }
    val framed: @Composable () -> Unit = {
        Box(Modifier.fillMaxSize()) {
            androidx.compose.foundation.pager.HorizontalPager(
                state = pagerState,
                modifier = Modifier.fillMaxSize().testTag(LIBRARY_FACES_TAG),
                beyondViewportPageCount = 1,
            ) { face ->
                when (face) {
                    0 -> libraryFace()
                    1 -> playlistsFace()
                    2 -> artistsFace()
                    3 -> smartFace()
                    else -> spotifyFace()
                }
            }
            // The header floats over the faces, transparent: their content scrolls under its glass.
            header()
        }
    }
    Box(
        Modifier.fillMaxSize().pointerInput(Unit) {
            awaitPointerEventScope {
                try {
                    while (true) {
                        val event = awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial)
                        fingers = event.changes.count { it.pressed }
                    }
                } finally {
                    fingers = 0
                }
            }
        },
    ) {
        // Pull to refresh only when there's an account to refresh from.
        if (signedIn) {
            com.sonora.ui.components.MarkRefreshBox(
                isRefreshing = refreshing && pulled,
                onRefresh = { pulled = true; refresh() },
                modifier = Modifier.fillMaxSize(),
                backdrop = { washes() },
            ) { framed() }
        } else {
            washes()
            framed()
        }
    }
}

/**
 * A washed face's backdrop, kept level with its face: it slides in and out with the face as
 * the faces turn, ending at the face's edge where it meets its neighbour, and runs on past the
 * page on its other sides (under the rail on a wide window) as the page's own backdrop does.
 */
@Composable
private fun FaceWash(face: Int, pager: androidx.compose.foundation.pager.PagerState, content: @Composable () -> Unit) {
    val direction = if (androidx.compose.ui.platform.LocalLayoutDirection.current == androidx.compose.ui.unit.LayoutDirection.Rtl) -1f else 1f
    fun shift(width: Float): Float {
        val away = face - (pager.currentPage + pager.currentPageOffsetFraction)
        val page = pager.layoutInfo.pageSize.takeIf { it > 0 }?.toFloat() ?: width
        return away * (page + pager.layoutInfo.pageSpacing) * direction
    }
    Box(
        Modifier.fillMaxSize()
            .graphicsLayer {
                val s = shift(size.width)
                translationX = s
                alpha = if (kotlin.math.abs(s) >= size.width) 0f else 1f
            }
            .drawWithContent {
                val s = shift(size.width)
                if (kotlin.math.abs(s) >= size.width) return@drawWithContent
                val far = size.width * 4f
                // Cut at its own face's edge on the side its neighbour is showing.
                val left = if (s > 0.5f) 0f else -far
                val right = if (s < -0.5f) size.width else size.width + far
                clipRect(left, -far, right, size.height + far) { this@drawWithContent.drawContent() }
            },
    ) { content() }
}

/**
 * Behind a playlist face: the cover of the first playlist in view (the list's first, before the
 * face has been shown), blurred across the top and running down into its colour, following the
 * scroll, as on the old pages. Until a cover's colour has been read it wears the colour it had
 * last ([LibraryWashMemory]), never bare background, and eases from one colour to the next.
 */
@Composable
private fun TabWash(face: Int, rows: List<LibraryPlaylistRow>, listState: androidx.compose.foundation.lazy.LazyListState, still: Boolean) {
    val byKey = remember(rows) { rows.associateBy { it.key } }
    val coverUrl by remember(byKey, rows) {
        androidx.compose.runtime.derivedStateOf {
            fun cover(row: LibraryPlaylistRow) = row.url ?: row.local?.songs?.firstOrNull()?.thumbnailUrl
            (listState.layoutInfo.visibleItemsInfo.firstNotNullOfOrNull { item -> byKey[item.key]?.let(::cover) }
                ?: rows.firstNotNullOfOrNull(::cover))?.artworkAt(CARD_ART_PX)
        }
    }
    // The last colour read stays until the next cover's is in, so a new cover eases over from it.
    val seed = com.sonora.ui.theme.rememberArtworkSeed(coverUrl, keepLast = true)
    androidx.compose.runtime.SideEffect { if (seed != null) LibraryWashMemory.remember(face, seed) }
    val background = MaterialTheme.colorScheme.background
    val waiting = LibraryWashMemory.recall(face)?.let { androidx.compose.ui.graphics.lerp(background, it, 0.24f) }
        ?: androidx.compose.ui.graphics.lerp(background, MaterialTheme.colorScheme.surfaceContainerHigh, 0.7f)
    val accent by androidx.compose.animation.animateColorAsState(
        when {
            coverUrl == null -> background
            seed != null -> androidx.compose.ui.graphics.lerp(background, seed, 0.24f)
            else -> waiting
        },
        if (still) androidx.compose.animation.core.snap() else androidx.compose.animation.core.tween(800), label = "tabAccent",
    )
    // On under the rail to the window's edges, on a wide window.
    Box(
        Modifier.fillMaxSize().pageBleed().background(
            Brush.verticalGradient(0f to accent, 0.6f to accent, 1f to androidx.compose.ui.graphics.lerp(background, accent, 0.45f)),
        ),
    ) {
        coverUrl?.let { CoverWash(it, accent, Modifier.fillMaxWidth().height(440.dp), still = still) }
    }
}

/** The sort button and its menu, as the playlist pages carry in their top pill. */
@Composable
private fun SortPill(order: PlaylistOrder, sorting: Boolean, onSorting: (Boolean) -> Unit, onOrder: (PlaylistOrder) -> Unit) {
    Box {
        IconButton(onClick = { onSorting(true) }) { Icon(ImageVector.vectorResource(AppIcons.Sort), "Sort playlists") }
        androidx.compose.material3.DropdownMenu(sorting, { onSorting(false) }, shape = AppShapes.large) {
            PlaylistOrder.entries.filter { it.base == it }.forEach { o ->
                androidx.compose.material3.DropdownMenuItem(
                    text = { Text(if (o == order.base) order.label else o.label, fontWeight = if (o == order.base) FontWeight.SemiBold else null) },
                    trailingIcon = if (o == order.base) ({ Icon(ImageVector.vectorResource(AppIcons.Check), null) }) else null,
                    onClick = { onOrder(if (o == order.base) order.toggle() else o); onSorting(false) },
                )
            }
        }
    }
}

/** The sort button for the smart face: the same pill, over the smart playlists' own orders. */
@Composable
private fun SmartSortPill(order: SmartOrder, sorting: Boolean, onSorting: (Boolean) -> Unit, onOrder: (SmartOrder) -> Unit) {
    Box {
        IconButton(onClick = { onSorting(true) }) { Icon(ImageVector.vectorResource(AppIcons.Sort), "Sort smart playlists") }
        androidx.compose.material3.DropdownMenu(sorting, { onSorting(false) }, shape = AppShapes.large) {
            SmartOrder.entries.filter { it == SmartOrder.NEWEST || it == SmartOrder.NAME }.forEach { o ->
                androidx.compose.material3.DropdownMenuItem(
                    text = { Text(if (o == order.base) order.label else o.label, fontWeight = if (o == order.base) FontWeight.SemiBold else null) },
                    trailingIcon = if (o == order.base) ({ Icon(ImageVector.vectorResource(AppIcons.Check), null) }) else null,
                    onClick = { onOrder(if (o == order.base) order.toggle() else o); onSorting(false) },
                )
            }
        }
    }
}

/**
 * The colours each washed face last wore, kept for as long as the app runs: a face (or one
 * coming back with Library) starts from these rather than from bare background while its
 * cover is read again.
 */
internal object LibraryWashMemory {
    private val seeds = java.util.concurrent.ConcurrentHashMap<Int, Color>()

    fun remember(face: Int, seed: Color) { seeds[face] = seed }

    /** The face's own last colour, else a neighbouring face's. */
    fun recall(face: Int): Color? = seeds[face] ?: seeds.values.firstOrNull()

    @androidx.annotation.VisibleForTesting
    fun forget() = seeds.clear()
}

/** How far off a face the faces may sit, as a share of a page, and still count as on it. */
private const val LOOSE_FACE = 0.001f

/** The pager of Library's faces, for tests. */
internal const val LIBRARY_FACES_TAG = "library-faces"

/** The pills where Library's title was: the page itself, its playlists, and Spotify's own face. */
@Composable
private fun LibrarySwitch(tab: Int, rowState: androidx.compose.foundation.lazy.LazyListState, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    // The selected pill is always kept in sight: the row scrolls it into view on its own.
    LaunchedEffect(tab) { rowState.animateScrollToItem(tab) }
    androidx.compose.foundation.lazy.LazyRow(
        state = rowState,
        modifier = modifier.fillMaxHeight().clip(androidx.compose.foundation.shape.RoundedCornerShape(50)),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        item { SwitchPill(com.sonora.ui.theme.tr("Library"), selected = tab == 0, glyph = { tint -> Icon(ImageVector.vectorResource(AppIcons.LibraryMusic), null, Modifier.size(20.dp), tint = tint) }) { onSelect(0) } }
        item { SwitchPill("Playlists", selected = tab == 1, glyph = { tint -> Icon(ImageVector.vectorResource(AppIcons.PlaylistPlay), null, Modifier.size(20.dp), tint = tint) }) { onSelect(1) } }
        item { SwitchPill("Artists", selected = tab == 2, glyph = { tint -> Icon(ImageVector.vectorResource(AppIcons.Person), null, Modifier.size(20.dp), tint = tint) }) { onSelect(2) } }
        item { SwitchPill("Smart playlists", selected = tab == 3, glyph = { tint -> Icon(ImageVector.vectorResource(AppIcons.AutoAwesome), null, Modifier.size(20.dp), tint = tint) }) { onSelect(3) } }
        item {
            SwitchPill("Spotify", selected = tab == 4, glyph = {
                androidx.compose.foundation.Image(androidx.compose.ui.res.painterResource(com.sonora.R.drawable.ic_spotify), null, Modifier.size(20.dp))
            }) { onSelect(4) }
        }
    }
}

@Composable
private fun SwitchPill(label: String, selected: Boolean, glyph: @Composable (Color) -> Unit, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    // The Material look: the picked one a filled tonal pill (secondary container), as Expressive's chips are.
    val expressive = com.sonora.ui.theme.expressiveLook()
    val content = when {
        selected && expressive -> scheme.onSecondaryContainer
        selected -> scheme.surface
        else -> scheme.onSurfaceVariant
    }
    val fill = when {
        selected && expressive -> scheme.secondaryContainer
        selected -> scheme.onSurface
        else -> Color.Transparent
    }
    Row(
        modifier.clip(RoundedCornerShape(50)).background(fill)
            .selectable(selected = selected, role = androidx.compose.ui.semantics.Role.Tab, onClick = onClick).fillMaxHeight().padding(horizontal = 22.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        glyph(content)
        Text(label, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, color = content)
    }
}

/** The orders "Show all" can put playlists in. Pinned ones stay first in each. */
private enum class PlaylistOrder(val label: String) {
    LIBRARY("Where they're from"), PLAYED("Most played"), NEWEST("Newest first"), NAME("A to Z"), SONGS("Most songs"),
    LIBRARY_REVERSED("Where they're from (reversed)"), PLAYED_REVERSED("Least played"),
    NEWEST_REVERSED("Oldest first"), NAME_REVERSED("Z to A"), SONGS_REVERSED("Fewest songs");

    val base: PlaylistOrder
        get() = when (this) {
            LIBRARY_REVERSED -> LIBRARY
            PLAYED_REVERSED -> PLAYED
            NEWEST_REVERSED -> NEWEST
            NAME_REVERSED -> NAME
            SONGS_REVERSED -> SONGS
            else -> this
        }

    fun toggle(): PlaylistOrder = when (this) {
        LIBRARY -> LIBRARY_REVERSED
        PLAYED -> PLAYED_REVERSED
        NEWEST -> NEWEST_REVERSED
        NAME -> NAME_REVERSED
        SONGS -> SONGS_REVERSED
        else -> base
    }

    fun sort(rows: List<LibraryPlaylistRow>): List<LibraryPlaylistRow> = when (this) {
        LIBRARY -> rows
        LIBRARY_REVERSED -> rows.asReversed()
        PLAYED -> rows.sortedByDescending { it.plays }
        PLAYED_REVERSED -> rows.sortedBy { it.plays }
        NEWEST -> rows.sortedByDescending { it.local?.createdAt ?: 0L }
        NEWEST_REVERSED -> rows.sortedBy { it.local?.createdAt ?: Long.MAX_VALUE }
        NAME -> rows.sortedBy { it.title.lowercase() }
        NAME_REVERSED -> rows.sortedByDescending { it.title.lowercase() }
        SONGS -> rows.sortedByDescending { it.local?.songs?.size ?: -1 }
        SONGS_REVERSED -> rows.sortedBy { it.local?.songs?.size ?: Int.MAX_VALUE }
    }
}

/** The orders the smart face can put its playlists in. */
private enum class SmartOrder(val label: String) {
    // The store keeps the newest first, so "as created" was Newest first under another name:
    // it's the other way round now. (Its name stays, for an order kept from before.)
    NEWEST("Newest first"), CREATED("Oldest first"), NAME("A to Z"), NAME_REVERSED("Z to A");

    val base: SmartOrder get() = if (this == CREATED) NEWEST else if (this == NAME_REVERSED) NAME else this
    fun toggle(): SmartOrder = when (this) {
        NEWEST -> CREATED
        CREATED -> NEWEST
        NAME -> NAME_REVERSED
        NAME_REVERSED -> NAME
    }

    fun sort(lists: List<com.sonora.data.library.SmartPlaylist>): List<com.sonora.data.library.SmartPlaylist> = when (this) {
        CREATED -> lists.sortedBy { it.createdAt }
        NEWEST -> lists.sortedByDescending { it.createdAt }
        NAME -> lists.sortedBy { it.name.lowercase() }
        NAME_REVERSED -> lists.sortedByDescending { it.name.lowercase() }
    }
}


/**
 * A cover blurred and spread wide, fading down into [into]. Before Android 12, which
 * can't blur, a tiny copy of it stretched to fill gives the same soft wash.
 */
@Composable
internal fun CoverWash(url: String, into: Color, modifier: Modifier, still: Boolean = false) {
    Box(modifier.clipToBounds()) {
        val blurs = android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.S
        androidx.compose.animation.Crossfade(url, animationSpec = if (still) androidx.compose.animation.core.snap() else androidx.compose.animation.core.tween(800), label = "coverWash") { u ->
            Artwork(
                if (blurs) u else u.artworkAt(24),
                Modifier.fillMaxSize().graphicsLayer { scaleX = 1.5f; scaleY = 1.5f; alpha = 0.8f }
                    .then(if (blurs) Modifier.blur(70.dp) else Modifier),
                shape = androidx.compose.ui.graphics.RectangleShape,
            )
        }
        Box(Modifier.matchParentSize().background(Brush.verticalGradient(0f to into.copy(alpha = 0.1f), 0.6f to into.copy(alpha = 0.55f), 1f to into)))
    }
}

/** A tile that does something rather than open a playlist: a picture in a dark square, a name and a line under it. */
@Composable
private fun ActionTile(
    title: String,
    subtitle: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    background: Brush? = null,
    /** In the Material look, which coloured container fills the tile (see tonalContainer). */
    tone: Int = 0,
    art: @Composable () -> Unit,
) {
    if (com.sonora.ui.theme.expressiveLook()) {
        // Material 3 Expressive: the whole tile one rounded tonal card, the picture a deeper
        // square of the same colour inside it.
        val (container, ink) = com.sonora.ui.theme.tonalContainer(tone)
        Column(
            modifier.clip(MaterialTheme.shapes.large).background(container)
                .then(Modifier.menuClickable(onClick = onClick, onLongClick = null)).padding(8.dp),
        ) {
            Box(
                Modifier.fillMaxWidth().aspectRatio(1f).clip(MaterialTheme.shapes.medium).background(ink.copy(alpha = 0.12f)),
                Alignment.Center,
            ) { androidx.compose.runtime.CompositionLocalProvider(androidx.compose.material3.LocalContentColor provides ink) { art() } }
            TileText(title, subtitle, ink)
        }
        return
    }
    Column(modifier.clip(MaterialTheme.shapes.large).then(Modifier.menuClickable(onClick = onClick, onLongClick = null)).padding(6.dp)) {
        Box(
            Modifier.fillMaxWidth().aspectRatio(1f).clip(MaterialTheme.shapes.large)
                .then(if (background != null) Modifier.background(background) else Modifier.background(MaterialTheme.colorScheme.surfaceContainerHigh)),
            Alignment.Center,
        ) { art() }
        TileText(title, subtitle)
    }
}

@Composable
private fun NewPlaylistTile(signedIn: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    ActionTile("New playlist", if (signedIn) "Saved to YouTube Music" else "On this phone", onClick, modifier, tone = 1) {
        Icon(ImageVector.vectorResource(AppIcons.Add), null, Modifier.size(44.dp))
    }
}

/** Liked songs as a playlist, in purple running into pink. */
@Composable
private fun LikedTile(count: Int, onClick: () -> Unit, modifier: Modifier = Modifier) {
    ActionTile("Liked Music", if (count == 0) "Auto playlist" else com.sonora.i18n.Tr.f("Auto playlist · {0} songs", count), onClick, modifier,
        background = Brush.verticalGradient(listOf(com.sonora.ui.theme.SonoraColors.LikedSeed, com.sonora.ui.theme.SonoraColors.LikedPinkEnd)), tone = 0) {
        // In the Material look the thumb takes the tonal card's own ink.
        val expressive = com.sonora.ui.theme.expressiveLook()
        Icon(ImageVector.vectorResource(AppIcons.ThumbUp), null, Modifier.size(if (expressive) 56.dp else 72.dp),
            tint = if (expressive) androidx.compose.material3.LocalContentColor.current else Color.White)
    }
}

@Composable
private fun TileText(title: String, subtitle: String, ink: Color? = null) {
    // On a tonal card (the Material look) both lines take the card's ink, with room under them.
    Text(title, Modifier.padding(top = 8.dp, start = if (ink != null) 4.dp else 0.dp), style = MaterialTheme.typography.titleSmall,
        color = ink ?: Color.Unspecified, maxLines = 2, overflow = TextOverflow.Ellipsis)
    Text(subtitle, Modifier.padding(start = if (ink != null) 4.dp else 0.dp, bottom = if (ink != null) 4.dp else 0.dp),
        style = MaterialTheme.typography.bodySmall, color = ink?.copy(alpha = 0.78f) ?: MaterialTheme.colorScheme.onSurfaceVariant,
        maxLines = 1, overflow = TextOverflow.Ellipsis)
}

@Composable
internal fun PlaylistRow(
    art: String?,
    title: String,
    subtitle: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    cover: (@Composable () -> Unit)? = null,
    /** Where the playlist comes from, as a small tag before [subtitle]. */
    from: String? = null,
    onLongClick: (() -> Unit)? = null,
) {
    Row(
        modifier.fillMaxWidth().then(Modifier.menuClickable(onClick = onClick, onLongClick = onLongClick)).padding(horizontal = 16.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (cover != null) {
            cover()
        } else if (art != null) {
            Artwork(art.artworkAt(CARD_ART_PX), Modifier.size(56.dp), AppShapes.medium)
        } else {
            Box(Modifier.size(56.dp).clip(AppShapes.medium).background(MaterialTheme.colorScheme.surfaceContainerHigh), Alignment.Center) {
                Icon(ImageVector.vectorResource(AppIcons.QueueMusic), null)
            }
        }
        Column(Modifier.padding(start = 14.dp).weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (from != null) SourceTag(from, Modifier.padding(end = 6.dp))
                Text(subtitle, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** A playlist as a line of the list: cover, name, where it's from; held down, it can be pinned. */
@Composable
private fun PlaylistLine(row: LibraryPlaylistRow, modifier: Modifier = Modifier) {
    PinnableRow(row.pin, modifier) { onLongClick ->
        PlaylistRow(
            row.url, row.title, row.subtitle, row.onClick,
            from = row.source.takeIf { it == "Spotify" },
            onLongClick = onLongClick,
            cover = if (row.local != null && row.url == null) ({
                com.sonora.ui.components.PlaylistCover(row.local.name, row.local.songs.map { it.thumbnailUrl }, Modifier.size(56.dp))
            }) else null,
        )
    }
}

/** A line of the list that does something rather than open a playlist: an icon in a square, a name and a line under it. */
@Composable
private fun ActionLine(icon: ImageVector?, title: String, subtitle: String, picture: (@Composable () -> Unit)? = null, onClick: () -> Unit) {
    PlaylistRow(null, title, subtitle, onClick, cover = {
        Box(Modifier.size(56.dp).clip(AppShapes.medium).background(MaterialTheme.colorScheme.surfaceContainerHigh), Alignment.Center) {
            if (picture != null) picture() else if (icon != null) Icon(icon, null, Modifier.size(26.dp))
        }
    })
}

/** A source's name over its playlists in the list. */
@Composable
private fun GroupLabel(name: String) {
    Text(
        name, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 4.dp),
    )
}

/** Playlists in the list's groups: the pinned ones first, in the order pinned, then each source's, in [rows]' order. */
private fun playlistGroups(rows: List<LibraryPlaylistRow>, pinned: List<String>): List<Pair<String, List<LibraryPlaylistRow>>> {
    val pins = pinned.mapNotNull { key -> rows.firstOrNull { it.pin == key } }
    val rest = rows.filter { it !in pins }
    return buildList {
        if (pins.isNotEmpty()) add(PINNED to pins)
        listOf("Spotify", "YouTube Music", "On this phone").forEach { source ->
            rest.filter { it.source == source }.takeIf { it.isNotEmpty() }?.let { add(source to it) }
        }
    }
}

private const val PINNED = "Pinned"
/** How many of a source's playlists the list shows before "Show more". */
private const val LIST_FOLD = 5

/** A playlist as a tile, for the sideways rows; held down, it can be pinned. */
@Composable
private fun PlaylistTile(row: LibraryPlaylistRow, modifier: Modifier = Modifier) {
    PinnableRow(row.pin, modifier) { onLongClick ->
        // The playlist's page grows out of its cover (see CoverMorph).
        val morph = com.sonora.ui.components.rememberCoverMorph(row.pin, MaterialTheme.shapes.medium)
        val cover = Modifier.fillMaxWidth().aspectRatio(1f).coverMorphCard(morph)
        // In the Material look each tile is a rounded card around its cover.
        val card = if (com.sonora.ui.theme.expressiveLook()) com.sonora.ui.theme.expressiveCard() else null
        Column(
            Modifier.clip(if (card != null) MaterialTheme.shapes.large else MaterialTheme.shapes.medium)
                .then(if (card != null) Modifier.background(card.first) else Modifier)
                .then(Modifier.menuClickable(onClick = { morph?.tap(); row.onClick() }, onLongClick = onLongClick))
                .padding(if (card != null) 8.dp else 6.dp),
        ) {
            if (row.local != null && row.url == null) com.sonora.ui.components.PlaylistCover(row.title,
                row.local.songs.map { it.thumbnailUrl }, cover, MaterialTheme.shapes.medium, named = false)
            else Artwork(row.url.artworkAt(CARD_ART_PX), cover, MaterialTheme.shapes.medium)
            TileText(row.title, if (row.local != null) "${row.source} · ${row.subtitle}" else row.subtitle, card?.second)
        }
    }
}

/** A followed artist: its picture in a circle, its name under it. A tap opens its page. */
@Composable
private fun ArtistTile(artist: com.sonora.data.releases.NewReleases.Followed, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Column(modifier.clip(MaterialTheme.shapes.medium).then(Modifier.menuClickable(onClick = onClick, onLongClick = {})).padding(6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Artwork(artist.thumbnailUrl.artworkAt(CARD_ART_PX), Modifier.fillMaxWidth().aspectRatio(1f), androidx.compose.foundation.shape.CircleShape)
        Text(
            artist.name,
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
        )
    }
}

/** A recently played song on Library's shelf: its cover, its name and artist under it. A tap plays the shelf from that song. The song the player has now wears a small badge of level bars over its corner: dancing while it plays, resting low while it is paused. */
@Composable
private fun RecentTile(song: Song, modifier: Modifier = Modifier, current: Boolean = false, playing: Boolean = false, onPlay: () -> Unit) {
    Column(modifier.clip(MaterialTheme.shapes.medium).then(Modifier.menuClickable(onClick = onPlay, onLongClick = {})).padding(6.dp)) {
        Box {
            Artwork(song.thumbnailUrl.artworkAt(CARD_ART_PX), Modifier.fillMaxWidth().aspectRatio(1f), MaterialTheme.shapes.medium)
            if (current) {
                Box(
                    Modifier.align(Alignment.BottomEnd).padding(8.dp).size(36.dp).clip(androidx.compose.foundation.shape.CircleShape)
                        .background(androidx.compose.ui.graphics.Color.Black.copy(alpha = 0.62f)),
                    contentAlignment = Alignment.Center,
                ) {
                    NowPlayingBars(playing = playing, color = androidx.compose.ui.graphics.Color.White)
                }
            }
        }
        TileText(song.title, song.artist)
    }
}


/** [content] with a long press that offers to pin playlist [pin] to the top of Library, or unpin it. */
@Composable
private fun PinnableRow(pin: String, modifier: Modifier = Modifier, content: @Composable (onLongClick: () -> Unit) -> Unit) {
    var menu by remember { mutableStateOf(false) }
    val pinned = AppSettings.ui.collectAsState().value.pinnedPlaylists.contains(pin)
    Box(modifier) {
        content { menu = true }
        androidx.compose.material3.DropdownMenu(menu, { menu = false }, shape = AppShapes.large) {
            androidx.compose.material3.DropdownMenuItem(
                text = { Text(if (pinned) "Unpin" else "Pin to the top") },
                leadingIcon = { Icon(ImageVector.vectorResource(AppIcons.PushPin), null) },
                onClick = { menu = false; LibraryPins.toggle(pin) },
            )
        }
    }
}

/** Spotify's green, for the tag on playlists brought over from it. */
private val SpotifyGreen = com.sonora.ui.theme.SonoraColors.BrandSpotify

/** A small tag naming where a playlist comes from: "Spotify" in Spotify's green. */
@Composable
internal fun SourceTag(name: String, modifier: Modifier = Modifier) {
    Text(
        name,
        style = MaterialTheme.typography.labelMedium,
        color = SpotifyGreen,
        maxLines = 1,
        modifier = modifier
            .clip(AppShapes.extraSmall)
            .background(SpotifyGreen.copy(alpha = 0.16f))
            .padding(horizontal = 6.dp, vertical = 1.dp),
    )
}

@Composable
internal fun NameDialog(title: String, initial: String, onDismiss: () -> Unit, onConfirm: (String) -> Unit) {
    var name by remember { mutableStateOf(initial) }
    FloatingDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { OutlinedTextField(name, { name = it }, singleLine = true, placeholder = { Text("Name") }) },
        confirmButton = { SheetButton("Save", onClick = { onConfirm(name) }) },
        dismissButton = { SheetButton("Cancel", onClick = onDismiss, closes = true) },
    )
}

/**
 * Names a new playlist. Signed in, it can go on YouTube Music too (on unless
 * turned off), with a choice of who can see it there; [onCreate] gets that
 * privacy, or null for a playlist on this phone only.
 */
@Composable
internal fun NewPlaylistDialog(signedIn: Boolean, onDismiss: () -> Unit, onCreate: (String, PlaylistPrivacy?) -> Unit) {
    var name by remember { mutableStateOf("") }
    var online by remember { mutableStateOf(true) }
    var privacy by remember { mutableStateOf(PlaylistPrivacy.PRIVATE) }
    FloatingDialog(
        onDismissRequest = onDismiss,
        title = { Text("New playlist") },
        text = {
            Column {
                OutlinedTextField(name, { name = it }, singleLine = true, placeholder = { Text("Name") })
                if (signedIn) AccountCopyOptions(online, { online = it }, privacy, { privacy = it }, Modifier.padding(top = 12.dp))
            }
        },
        confirmButton = { SheetButton("Save", onClick = { onCreate(name, privacy.takeIf { signedIn && online }) }) },
        dismissButton = { SheetButton("Cancel", onClick = onDismiss, closes = true) },
    )
}

/** Puts a playlist that so far lives only on this phone on YouTube Music too, with who can see it there. */
@Composable
internal fun SaveToAccountDialog(name: String, onDismiss: () -> Unit, onSave: (PlaylistPrivacy) -> Unit) {
    var privacy by remember { mutableStateOf(PlaylistPrivacy.PRIVATE) }
    FloatingDialog(
        onDismissRequest = onDismiss,
        title = { Text("Save to YouTube Music") },
        text = {
            Column {
                Text(com.sonora.i18n.Tr.f("Makes a copy of {0} on YouTube Music, songs and all. Changes you make here go there too.", name))
                com.sonora.ui.components.PillSegmented(PlaylistPrivacy.entries, privacy, { it.label }, { privacy = it }, Modifier.padding(top = 16.dp))
                Text(privacy.meaning, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(top = 8.dp))
            }
        },
        confirmButton = { SheetButton("Save", onClick = { onSave(privacy) }) },
        dismissButton = { SheetButton("Cancel", onClick = onDismiss, closes = true) },
    )
}
