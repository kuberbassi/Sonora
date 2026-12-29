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
import com.sonora.ui.theme.SonoraColors
import com.sonora.ui.theme.brushedAluminium
import com.sonora.ui.theme.gunmetalPanel
import com.sonora.ui.theme.matteMetallicLook
import com.sonora.ui.theme.satinRim

/**
 * A washed face's backdrop, kept level with its face: it slides in and out with the face as
 * the faces turn, ending at the face's edge where it meets its neighbour, and runs on past the
 * page on its other sides (under the rail on a wide window) as the page's own backdrop does.
 */
@Composable
internal fun FaceWash(face: Int, pager: androidx.compose.foundation.pager.PagerState, content: @Composable () -> Unit) {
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
internal fun TabWash(face: Int, rows: List<LibraryPlaylistRow>, listState: androidx.compose.foundation.lazy.LazyListState, still: Boolean) {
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
internal fun SortPill(order: PlaylistOrder, sorting: Boolean, onSorting: (Boolean) -> Unit, onOrder: (PlaylistOrder) -> Unit) {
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
internal fun SmartSortPill(order: SmartOrder, sorting: Boolean, onSorting: (Boolean) -> Unit, onOrder: (SmartOrder) -> Unit) {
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
internal const val LOOSE_FACE = 0.001f

/** The pager of Library's faces, for tests. */
internal const val LIBRARY_FACES_TAG = "library-faces"

/** The pills where Library's title was: the page itself, its playlists, and Spotify's own face. */
@Composable
internal fun LibrarySwitch(tab: Int, rowState: androidx.compose.foundation.lazy.LazyListState, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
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
    val matte = !expressive && matteMetallicLook()
    val content = when {
        selected && expressive -> scheme.onSecondaryContainer
        selected && matte -> SonoraColors.InkDark
        selected -> scheme.surface
        matte -> SonoraColors.TextSecondary
        else -> scheme.onSurfaceVariant
    }
    val fill = when {
        selected && expressive -> scheme.secondaryContainer
        selected -> scheme.onSurface
        else -> Color.Transparent
    }
    val pillShape = RoundedCornerShape(50)
    val pillSurface = if (selected && matte) Modifier.brushedAluminium(pillShape, rimAlpha = 0.56f)
    else Modifier.clip(pillShape).background(fill)
    Row(
        modifier.then(pillSurface)
            .selectable(selected = selected, role = androidx.compose.ui.semantics.Role.Tab, onClick = onClick).fillMaxHeight().padding(horizontal = if (matte) 15.dp else 22.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (matte) 6.dp else 8.dp),
    ) {
        glyph(content)
        Text(label, style = if (matte) MaterialTheme.typography.labelLarge else MaterialTheme.typography.titleMedium, fontWeight = if (matte) FontWeight.Medium else FontWeight.SemiBold, color = content)
    }
}

/** The orders "Show all" can put playlists in. Pinned ones stay first in each. */
internal enum class PlaylistOrder(val label: String) {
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
internal enum class SmartOrder(val label: String) {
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
internal fun ActionTile(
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
    val matte = matteMetallicLook()
    Column(modifier.clip(MaterialTheme.shapes.large).then(Modifier.menuClickable(onClick = onClick, onLongClick = null)).padding(6.dp)) {
        val artMod = when {
            background != null && matte -> Modifier.fillMaxWidth().aspectRatio(1f).clip(MaterialTheme.shapes.large).background(background).satinRim(MaterialTheme.shapes.large)
            background != null -> Modifier.fillMaxWidth().aspectRatio(1f).clip(MaterialTheme.shapes.large).background(background)
            matte -> Modifier.fillMaxWidth().aspectRatio(1f).gunmetalPanel(MaterialTheme.shapes.large, raised = true)
            else -> Modifier.fillMaxWidth().aspectRatio(1f).clip(MaterialTheme.shapes.large).background(MaterialTheme.colorScheme.surfaceContainerHigh)
        }
        Box(artMod, Alignment.Center) { art() }
        TileText(title, subtitle)
    }
}

@Composable
internal fun NewPlaylistTile(signedIn: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    ActionTile("New playlist", if (signedIn) "Saved to YouTube Music" else "On this phone", onClick, modifier, tone = 1) {
        Icon(ImageVector.vectorResource(AppIcons.Add), null, Modifier.size(44.dp))
    }
}

/** Liked songs as a playlist, in purple running into pink. */
@Composable
internal fun LikedTile(count: Int, onClick: () -> Unit, modifier: Modifier = Modifier) {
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
internal fun PlaylistLine(row: LibraryPlaylistRow, modifier: Modifier = Modifier) {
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
internal fun ActionLine(icon: ImageVector?, title: String, subtitle: String, picture: (@Composable () -> Unit)? = null, onClick: () -> Unit) {
    PlaylistRow(null, title, subtitle, onClick, cover = {
        Box(Modifier.size(56.dp).clip(AppShapes.medium).background(MaterialTheme.colorScheme.surfaceContainerHigh), Alignment.Center) {
            if (picture != null) picture() else if (icon != null) Icon(icon, null, Modifier.size(26.dp))
        }
    })
}

/** A source's name over its playlists in the list. */
@Composable
internal fun GroupLabel(name: String) {
    if (matteMetallicLook()) {
        Row(
            Modifier.padding(start = 20.dp, end = 20.dp, top = 18.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                Modifier
                    .width(16.dp)
                    .height(2.dp)
                    .background(SonoraColors.Silver.copy(alpha = 0.72f), CircleShape),
            )
            Text(
                name.uppercase(),
                style = MaterialTheme.typography.labelSmall.copy(
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = 1.4.sp,
                ),
                color = SonoraColors.Titanium,
            )
        }
        return
    }
    Text(
        name, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 4.dp),
    )
}

/** Playlists in the list's groups: the pinned ones first, in the order pinned, then each source's, in [rows]' order. */
internal fun playlistGroups(rows: List<LibraryPlaylistRow>, pinned: List<String>): List<Pair<String, List<LibraryPlaylistRow>>> {
    val pins = pinned.mapNotNull { key -> rows.firstOrNull { it.pin == key } }
    val rest = rows.filter { it !in pins }
    return buildList {
        if (pins.isNotEmpty()) add(PINNED to pins)
        listOf("Spotify", "YouTube Music", "On this phone").forEach { source ->
            rest.filter { it.source == source }.takeIf { it.isNotEmpty() }?.let { add(source to it) }
        }
    }
}

internal const val PINNED = "Pinned"
/** How many of a source's playlists the list shows before "Show more". */
internal const val LIST_FOLD = 5

/** A playlist as a tile, for the sideways rows; held down, it can be pinned. */
@Composable
internal fun PlaylistTile(row: LibraryPlaylistRow, modifier: Modifier = Modifier) {
    PinnableRow(row.pin, modifier) { onLongClick ->
        // The playlist's page grows out of its cover (see CoverMorph).
        val morph = com.sonora.ui.components.rememberCoverMorph(row.pin, MaterialTheme.shapes.medium)
        val matte = matteMetallicLook()
        val cover = Modifier.fillMaxWidth().aspectRatio(1f).coverMorphCard(morph)
            .then(if (matte) Modifier.satinRim(MaterialTheme.shapes.medium) else Modifier)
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
internal fun ArtistTile(artist: com.sonora.data.releases.NewReleases.Followed, modifier: Modifier = Modifier, onClick: () -> Unit) {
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
internal fun RecentTile(song: Song, modifier: Modifier = Modifier, current: Boolean = false, playing: Boolean = false, onPlay: () -> Unit) {
    Column(modifier.clip(MaterialTheme.shapes.medium).then(Modifier.menuClickable(onClick = onPlay, onLongClick = {})).padding(6.dp)) {
        val matte = matteMetallicLook()
        Box {
            Artwork(
                song.thumbnailUrl.artworkAt(CARD_ART_PX),
                Modifier.fillMaxWidth().aspectRatio(1f).then(if (matte) Modifier.satinRim(MaterialTheme.shapes.medium) else Modifier),
                MaterialTheme.shapes.medium,
            )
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
internal fun PinnableRow(pin: String, modifier: Modifier = Modifier, content: @Composable (onLongClick: () -> Unit) -> Unit) {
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
internal val SpotifyGreen = com.sonora.ui.theme.SonoraColors.BrandSpotify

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
