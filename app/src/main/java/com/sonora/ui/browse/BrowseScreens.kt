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

/** Callbacks every track list needs. */
@androidx.compose.runtime.Immutable
class SongActions(
    val currentVideoId: String?,
    val isPlaying: Boolean,
    /** songs, start index, shuffle, "Playing from" label. */
    val playAll: (List<Song>, Int, Boolean, String?) -> Unit,
    val playNext: (Song) -> Unit,
    val addToQueue: (Song) -> Unit,
    /** The "Playing from" label of the queue playing now, or null when it has none. */
    val queueSource: String? = null,
    /** Pause or resume what is playing, from where it is. */
    val togglePlayPause: () -> Unit = {},
    /** Actually making sound now, not still loading: a list's Pause waits for this. */
    val isSounding: Boolean = false,
    /** Shuffle with similar songs mixed in: a long press on Shuffle. */
    val smartShuffle: (List<Song>, String?) -> Unit = { songs, source -> playAll(songs, 0, true, source) },
    /**
     * A song on its own, with its radio after it: for a song from a row of songs that only sit
     * together loosely (Recently played, Listening history), whose neighbours have nothing to do with it.
     * Song, "Playing from" label.
     */
    val playSong: (Song, String?) -> Unit = { song, source -> playAll(listOf(song), 0, false, source) },
)

/** The same actions, with [onPlay] told each time something on the page starts playing. */
internal fun SongActions.alsoOnPlay(onPlay: () -> Unit): SongActions = SongActions(
    currentVideoId, isPlaying,
    playAll = { songs, index, shuffle, source -> onPlay(); playAll(songs, index, shuffle, source) },
    queueSource = queueSource,
    togglePlayPause = togglePlayPause,
    isSounding = isSounding,
    playNext = playNext,
    addToQueue = addToQueue,
    smartShuffle = { songs, source -> onPlay(); smartShuffle(songs, source) },
    playSong = { song, source -> onPlay(); playSong(song, source) },
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun CollapsingBar(
    title: String,
    listState: LazyListState,
    onBack: () -> Unit,
    forceCollapsed: Boolean = false,
    artworkBehind: Boolean = true,
    actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {},
) {
    val scrolled by remember(listState) { derivedStateOf { listState.firstVisibleItemIndex > 0 } }
    val collapsed = forceCollapsed || scrolled
    // Once the header scrolls away the bar frosts in: the list under it is
    // blurred and washed with the page colour, and the frost thins out over
    // a short tail below the bar instead of stopping at a hard line.
    val frost by androidx.compose.animation.core.animateFloatAsState(if (collapsed) 1f else 0f, androidx.compose.animation.core.tween(260), label = "frost")
    val haze = LocalHazeState.current
    val page = MaterialTheme.colorScheme.background
    val density = androidx.compose.ui.platform.LocalDensity.current.density
    var tall by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    Box {
        if (frost > 0f) {
            Box(
                Modifier
                    .matchParentSize()
                    .layout { measurable, constraints ->
                        // Drawn taller than the bar by the tail; the bar's own size is unchanged.
                        val h = constraints.maxHeight + FROST_TAIL.roundToPx()
                        val p = measurable.measure(constraints.copy(minHeight = h, maxHeight = h))
                        layout(constraints.maxWidth, constraints.maxHeight) { p.place(0, 0) }
                    }
                    .onSizeChanged { tall = it.height }
                    .then(
                        if (haze == null) {
                            Modifier.graphicsLayer { alpha = frost }.drawBehind {
                                drawRect(Brush.verticalGradient(0f to page.copy(alpha = 0.96f), 0.7f to page.copy(alpha = 0.9f), 1f to page.copy(alpha = 0f)))
                            }
                        } else {
                            Modifier.hazeEffect(haze) {
                                alpha = frost
                                backgroundColor = page
                                tints = listOf(HazeTint(page.copy(alpha = 0.6f)))
                                blurRadius = 26.dp
                                noiseFactor = 0.03f
                                progressive = HazeProgressive.verticalGradient(
                                    easing = androidx.compose.animation.core.EaseIn,
                                    startY = tall - FROST_TAIL.value * density * 1.6f,
                                    startIntensity = 1f,
                                    endY = tall.toFloat(),
                                    endIntensity = 0f,
                                )
                            }
                        },
                    ),
            )
        }
        TopAppBar(
            title = {
                androidx.compose.animation.AnimatedVisibility(
                    collapsed,
                    enter = androidx.compose.animation.fadeIn() + androidx.compose.animation.slideInVertically { it / 2 },
                    exit = androidx.compose.animation.fadeOut(),
                ) { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            },
            navigationIcon = { GlassBackButton(onBack, Modifier.padding(start = 8.dp).size(48.dp)) },
            actions = {
                actions()
                Spacer(Modifier.width(8.dp))
            },
            // White over the cover, where grey sank into its colours; the page's
            // own text colour once the bar has frosted over the list.
            colors = TopAppBarDefaults.topAppBarColors(
                containerColor = Color.Transparent,
                actionIconContentColor = androidx.compose.animation.animateColorAsState(
                    if (collapsed || !artworkBehind) MaterialTheme.colorScheme.onSurface else Color.White, androidx.compose.animation.core.tween(260), label = "barIcons",
                ).value,
            ),
        )
    }
}

/** How far below the collapsed bar its frost reaches as it fades out. */
private val FROST_TAIL = 22.dp

@Composable
private fun PlayShuffleButtons(enabled: Boolean, onPlay: () -> Unit, onShuffle: () -> Unit, modifier: Modifier = Modifier, onSmartShuffle: (() -> Unit)? = null) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Button(onClick = onPlay, enabled = enabled, modifier = Modifier.weight(1f).height(52.dp)) {
            Icon(ImageVector.vectorResource(AppIcons.PlayArrow), null)
            Spacer(Modifier.width(8.dp))
            Text(com.sonora.ui.theme.tr("Play"))
        }
        ShuffleButton(onShuffle, onSmartShuffle, Modifier.weight(1f), enabled = enabled)
    }
}

/**
 * A list's Shuffle button; a long press starts smart shuffle, with similar
 * songs mixed in. The player's shuffle button cycles through a third state
 * instead, but this one starts a queue rather than holding a state, so a
 * second tap would have nothing to move on to. [compact] is the small round
 * glass button.
 */
@Composable
internal fun ShuffleButton(onShuffle: () -> Unit, onSmartShuffle: (() -> Unit)?, modifier: Modifier = Modifier, enabled: Boolean = true, compact: Boolean = false) {
    val smartAllowed = com.sonora.data.settings.AppSettings.playback.collectAsState().value.smartShuffle
    val context = androidx.compose.ui.platform.LocalContext.current
    val onLong: (() -> Unit)? = onSmartShuffle?.takeIf { smartAllowed && enabled }?.let { smart ->
        {
            com.sonora.data.Pills.info("Smart shuffle: similar songs mixed in", context)
            smart()
        }
    }
    val shape = if (compact) androidx.compose.foundation.shape.CircleShape else androidx.compose.material3.ButtonDefaults.filledTonalShape
    val press = Modifier.clip(shape).combinedClickable(
        enabled = enabled,
        role = androidx.compose.ui.semantics.Role.Button,
        onLongClickLabel = if (onLong != null) "Smart shuffle" else null,
        onLongClick = onLong,
        onClick = onShuffle,
    )
    if (compact) {
        // Glass, or in a page's header the page's accent when Settings › Page buttons asks for it.
        Box(modifier.size(44.dp).pageButtonFace(androidx.compose.foundation.shape.CircleShape).then(press), contentAlignment = Alignment.Center) {
            Icon(ImageVector.vectorResource(AppIcons.Shuffle), "Shuffle", Modifier.size(20.dp), tint = pageButtonInk())
        }
    } else {
        // Drawn like a FilledTonalButton, which has no long press of its own.
        val colors = MaterialTheme.colorScheme
        androidx.compose.material3.Surface(
            shape = shape,
            color = if (enabled) colors.secondaryContainer else colors.onSurface.copy(alpha = 0.12f),
            contentColor = if (enabled) colors.onSecondaryContainer else colors.onSurface.copy(alpha = 0.38f),
            modifier = modifier.height(52.dp).then(press),
        ) {
            Row(horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                Icon(ImageVector.vectorResource(AppIcons.Shuffle), null)
                Spacer(Modifier.width(8.dp))
                Text(com.sonora.ui.theme.tr("Shuffle"), style = MaterialTheme.typography.labelLarge)
            }
        }
    }
}

/**
 * The cover blurred and stretched behind a page's header, fading into the
 * page below it. Before Android 12, which can't blur, a tiny copy of the
 * cover stretched to fill makes the same soft wash.
 */
@Composable
internal fun HeaderBackdrop(
    url: String?,
    modifier: Modifier = Modifier,
    /** What it fades into at its foot: the page under it, plain or tinted (see [rememberCoverTint]). */
    into: Color = MaterialTheme.colorScheme.background,
) {
    if (url.isNullOrBlank()) return
    val background = into
    Box(modifier.clipToBounds().fadeOutAtFoot()) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && !com.sonora.data.settings.AppSettings.ui.collectAsState().value.reduceBlur) {
            Artwork(
                url,
                Modifier.matchParentSize().graphicsLayer { scaleX = 1.5f; scaleY = 1.5f; alpha = 0.85f }.blur(70.dp),
                shape = androidx.compose.ui.graphics.RectangleShape,
            )
        } else {
            Artwork(
                url.artworkAt(24),
                Modifier.matchParentSize().graphicsLayer { scaleX = 1.4f; scaleY = 1.4f; alpha = 0.7f },
                shape = androidx.compose.ui.graphics.RectangleShape,
            )
        }
        Box(
            Modifier.matchParentSize().background(
                Brush.verticalGradient(0f to background.copy(alpha = 0.15f), 0.55f to background.copy(alpha = 0.45f), 1f to background),
            ),
        )
    }
}

/**
 * Fades what it's on out to nothing over its last stretch, so a header melts
 * into the page's wash behind it. Ending on a solid colour drew a hard line
 * across the page wherever the header stopped, because the wash behind it is
 * pinned to the screen and is a different shade at every height.
 */
internal fun Modifier.fadeOutAtFoot(): Modifier = this
    .graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }
    .drawWithContent {
        drawContent()
        drawRect(
            Brush.verticalGradient(0.55f to Color.Black, 1f to Color.Transparent),
            blendMode = androidx.compose.ui.graphics.BlendMode.DstIn,
        )
    }

/**
 * A list page's cover, faded out over its lower half so it melts into whatever lies behind
 * the page (the cover's own blurred colour, or the plain background) with no edge where it
 * ends. Eased, so the fade has no visible start either.
 */
internal fun Modifier.meltIntoPage(): Modifier = this
    .graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }
    .drawWithContent {
        drawContent()
        drawRect(
            Brush.verticalGradient(
                0.40f to Color.Black,
                0.55f to Color.Black.copy(alpha = 0.86f),
                0.70f to Color.Black.copy(alpha = 0.55f),
                0.85f to Color.Black.copy(alpha = 0.2f),
                1f to Color.Transparent,
            ),
            blendMode = androidx.compose.ui.graphics.BlendMode.DstIn,
        )
    }

/**
 * The page's colour taken from a cover: its own colour laid lightly over the
 * background. A dark cover's colour is lifted to a mid tone first, and a
 * black-and-white one (which has no colour to read) gets a soft grey, so
 * neither leaves the page plain black.
 */
@Composable
internal fun rememberCoverTint(url: String?): Color {
    val background = MaterialTheme.colorScheme.background
    val seed = com.sonora.ui.theme.rememberArtworkSeed(url)
    val loaded = !url.isNullOrBlank()
    val tint by androidx.compose.animation.animateColorAsState(
        if (loaded) androidx.compose.ui.graphics.lerp(background, coverTone(seed, background.luminance() < 0.5f), 0.32f) else background,
        // The page's whole scheme is made from this, so each frame of the fade builds the page
        // again: where frames are short of time it changes at once, as the app's theme does.
        animationSpec = if (!com.sonora.ui.theme.schemeFades())
            androidx.compose.animation.core.snap() else androidx.compose.animation.core.tween(550),
        label = "coverTint",
    )
    return tint
}

/** [seed] at a tone that reads on the page: a mid tone on a dark page, a light one on a light page; grey without a seed. */
internal fun coverTone(seed: Color?, dark: Boolean): Color {
    val hct = com.materialkolor.hct.Hct.fromInt((seed ?: com.sonora.ui.theme.SonoraColors.NeutralSeed).toArgb())
    val tone = if (dark) hct.tone.coerceIn(42.0, 62.0) else hct.tone.coerceIn(70.0, 88.0)
    return Color(com.materialkolor.hct.Hct.from(hct.hue, if (seed == null) 0.0 else hct.chroma, tone).toInt())
}

/** The stops of the gradient a page wash paints: [tint] at the top, easing toward [base]. */
internal fun pageWashStops(tint: Color, base: Color): Array<Pair<Float, Color>> = arrayOf(
    0f to tint,
    0.45f to androidx.compose.ui.graphics.lerp(tint, base, 0.18f),
    // Not further toward the background than this: a dark cover's page would end in black.
    1f to androidx.compose.ui.graphics.lerp(tint, base, 0.3f),
)

/** A cover's second colour, glowing in from the side of a washed page; [tint] when it has none. */
@Composable
internal fun rememberPageGlow(tint: Color, artwork: String?): Color {
    val background = MaterialTheme.colorScheme.background
    val dark = background.luminance() < 0.5f
    val palette = com.sonora.ui.theme.rememberArtworkPalette(artwork)
    val still = com.sonora.data.settings.AppSettings.ui.collectAsState().value.reduceAnimation
    val glow by androidx.compose.animation.animateColorAsState(
        palette.getOrNull(1)?.let { androidx.compose.ui.graphics.lerp(background, coverTone(it, dark), if (dark) 0.36f else 0.18f) } ?: tint,
        animationSpec = if (still) androidx.compose.animation.core.snap() else androidx.compose.animation.core.tween(550),
        label = "ambientSecondary",
    )
    return glow
}

/**
 * The cover's colour behind the whole page, not just its header: even down the
 * top half of the screen, where the header fades into it, then easing toward
 * the plain background at the foot. On a box laid out with [pageBleed] by
 * [bleed], the glow keeps its place by the page and the bleed carries it on.
 */
@Composable
internal fun Modifier.coverWash(tint: Color, artwork: String? = null, bleed: com.sonora.ui.PageBleed? = null): Modifier {
    val background = MaterialTheme.colorScheme.background
    val secondary = rememberPageGlow(tint, artwork)
    return this.drawBehind {
        val (left, width) = pageBox(bleed)
        drawRect(Brush.verticalGradient(*pageWashStops(tint, background)))
        drawRect(Brush.radialGradient(listOf(secondary.copy(alpha = 0.65f), Color.Transparent),
            center = androidx.compose.ui.geometry.Offset(left + width * 0.9f, size.height * 0.3f),
            radius = maxOf(width, size.height * 0.7f).coerceAtLeast(1f)))
    }
}

/** The theme's own background outside a page tinted by [ListPageTint]; null on a plain page. */
private val LocalListBase = androidx.compose.runtime.compositionLocalOf<Color?> { null }
/** The cover a tinted page is coloured from. */
private val LocalListCover = androidx.compose.runtime.compositionLocalOf<String?> { null }
/** Which look a tinted page has behind its songs. */
private val LocalListLook = androidx.compose.runtime.compositionLocalOf { com.sonora.data.settings.ListBackground.PLAIN }
/** The page's accent for its header buttons, while Settings › Page buttons asks for it; see [rememberListAccent]. */
private val LocalListAccent = androidx.compose.runtime.compositionLocalOf<com.sonora.ui.components.PageAccent?> { null }

/**
 * The colour a list page's header buttons are filled with when Settings › Page buttons says
 * Accent colour: the cover's own colour at a tone that reads on the page (the one its tint is
 * mixed from, see [rememberCoverTint]), or [seed]'s for a drawn cover, or the theme's accent
 * when there's neither; with black or white on it, whichever reads. Null with glass buttons.
 */
@Composable
private fun rememberListAccent(coverUrl: String?, seed: Color?): com.sonora.ui.components.PageAccent? {
    val ui by com.sonora.data.settings.AppSettings.ui.collectAsState()
    if (ui.pageButtons != com.sonora.data.settings.PageButtons.ACCENT) return null
    val dark = MaterialTheme.colorScheme.background.luminance() < 0.5f
    val fromCover = com.sonora.ui.theme.rememberArtworkSeed(coverUrl?.takeIf { it.isNotBlank() })
    val target = (fromCover ?: seed)?.let { coverTone(it, dark) } ?: MaterialTheme.colorScheme.primary
    val fill by androidx.compose.animation.animateColorAsState(
        target,
        animationSpec = if (ui.reduceAnimation) androidx.compose.animation.core.snap() else androidx.compose.animation.core.tween(550),
        label = "pageAccent",
    )
    return com.sonora.ui.components.PageAccent(fill, com.sonora.ui.components.inkOn(fill))
}

/**
 * A playlist, album or Liked page with the background Settings ask for (Playlist page
 * background). Plain leaves the theme alone. Cover colour makes the page's background the
 * cover's own colour, so the hero fades into it and the bars and cards sit on it;
 * [ListPageWash], drawn behind the songs, adds the blur of the cover and the fade down the
 * page. [seed] colours a page whose cover is drawn, not loaded (Liked Music).
 */
@Composable
internal fun ListPageTint(coverUrl: String?, seed: Color? = null, content: @Composable () -> Unit) {
    val ui by com.sonora.data.settings.AppSettings.ui.collectAsState()
    val base = MaterialTheme.colorScheme
    val accent = rememberListAccent(coverUrl, seed)
    if (ui.listBackground == com.sonora.data.settings.ListBackground.PLAIN) {
        androidx.compose.runtime.CompositionLocalProvider(LocalListAccent provides accent, content = content)
        return
    }
    val dark = base.background.luminance() < 0.5f
    val fromCover = rememberCoverTint(coverUrl)
    val fromSeed by androidx.compose.animation.animateColorAsState(
        seed?.let { androidx.compose.ui.graphics.lerp(base.background, coverTone(it, dark), 0.32f) } ?: base.background,
        animationSpec = if (!com.sonora.ui.theme.schemeFades()) androidx.compose.animation.core.snap() else androidx.compose.animation.core.tween(550),
        label = "listSeedTint",
    )
    val tint = if (coverUrl.isNullOrBlank()) fromSeed else fromCover
    fun lift(f: Float) = androidx.compose.ui.graphics.lerp(tint, base.onSurface, f)
    val scheme = base.copy(
        background = tint,
        surface = tint,
        surfaceVariant = lift(0.14f),
        surfaceContainerLowest = lift(0.02f),
        surfaceContainerLow = lift(0.04f),
        surfaceContainer = lift(0.07f),
        surfaceContainerHigh = lift(0.10f),
        surfaceContainerHighest = lift(0.14f),
    )
    // The same scheme object while its colours are the same: a new one each time this ran
    // built the whole page again (see rememberSteadyScheme).
    MaterialTheme(colorScheme = com.sonora.ui.theme.rememberSteadyScheme(scheme)) {
        // The wash this page paints, shared with the bars frosted over it.
        // Read here, inside the scheme, so the glow is mixed against the
        // tint exactly as the wash behind the songs mixes it. The wash's
        // gradient eases toward the scheme's own background — the tint
        // itself — so the two colours it needs are the tint and this glow.
        val glow = rememberPageGlow(tint, coverUrl)
        androidx.compose.runtime.CompositionLocalProvider(
            LocalListBase provides base.background, LocalListCover provides coverUrl, LocalListLook provides ui.listBackground,
            LocalListAccent provides accent,
            com.sonora.ui.components.LocalPageWash provides com.sonora.ui.components.PageWash(tint, tint, glow),
            content = content,
        )
    }
}

/**
 * What a page tinted by [ListPageTint] has behind its songs: a soft blur of the cover across
 * the top, which shows once the hero has scrolled away, and the cover's colour easing back
 * toward the theme's own background at the foot. Draws nothing on a plain page.
 */
@Composable
internal fun ListPageWash() {
    // Recorded, while the page asks (PageBackdropScope), for the glass buttons in its header:
    // the wash lies behind the list, so they can bend it. A plain page records its plain colour.
    val base = LocalListBase.current
    if (base == null) {
        com.sonora.ui.components.PlainPageBackdrop()
        return
    }
    val cover = LocalListCover.current
    val tint = MaterialTheme.colorScheme.background
    val ui by com.sonora.data.settings.AppSettings.ui.collectAsState()
    if (LocalListLook.current == com.sonora.data.settings.ListBackground.AMBIENT) {
        // The artist page's look: the cover's colours washed down the page, its second colour
        // glowing in from the side, all fading back to the plain background at the very bottom.
        Box(Modifier.fillMaxSize().pageBleed().recordPageBackdrop().coverWash(tint, cover, com.sonora.ui.LocalPageBleed.current)) {
            Box(Modifier.matchParentSize().drawBehind {
                drawRect(Brush.verticalGradient(0f to Color.Transparent, 0.72f to Color.Transparent, 1f to base))
            })
        }
        return
    }
    // The page's colour is under this wash already; while it is recorded it is painted here
    // too, so the recording is the whole background rather than a blur over nothing.
    val recorded = com.sonora.ui.components.LocalPageBackdrop.current != null
    Box(Modifier.fillMaxSize().pageBleed().recordPageBackdrop().then(if (recorded) Modifier.background(tint) else Modifier)) {
        if (!cover.isNullOrBlank() && !ui.reduceBlur && !ui.liteMode) {
            com.sonora.ui.library.CoverWash(cover.artworkAt(com.sonora.data.model.CARD_ART_PX) ?: cover, tint, Modifier.fillMaxWidth().height(380.dp))
        }
        Box(Modifier.matchParentSize().drawBehind {
            drawRect(Brush.verticalGradient(0f to Color.Transparent, 0.6f to Color.Transparent, 1f to base.copy(alpha = 0.65f)))
        })
    }
}

/** The orders a list's songs can be shown in. */
internal enum class ListOrder(val label: String) {
    DEFAULT("Default order"),
    /** Newest first: playlists add songs at the end, so it's the list read from the bottom up. */
    RECENT("Recently added"),
    A_TO_Z("Alphabetical (A to Z)"),
    Z_TO_A("Alphabetical (Z to A)"),
    /** By artist, each artist's songs by album, then in the list's own order. */
    ARTIST("Artist"),
    /** By album name, each album's songs in the list's own order. */
    ALBUM("Album"),
    /** Newest release first, by the year of each song's album; songs with no year come last. */
    RELEASE("Release date"),
    DEFAULT_REVERSED("Default order (reversed)"),
    RECENT_REVERSED("Oldest added"),
    ARTIST_REVERSED("Artist (Z to A)"),
    ALBUM_REVERSED("Album (Z to A)"),
    RELEASE_REVERSED("Release date (oldest first)");

    val base: ListOrder
        get() = when (this) {
            DEFAULT_REVERSED -> DEFAULT
            RECENT_REVERSED -> RECENT
            Z_TO_A -> A_TO_Z
            ARTIST_REVERSED -> ARTIST
            ALBUM_REVERSED -> ALBUM
            RELEASE_REVERSED -> RELEASE
            else -> this
        }

    val reversed: Boolean get() = this != base

    fun toggle(): ListOrder = when (this) {
        DEFAULT -> DEFAULT_REVERSED
        RECENT -> RECENT_REVERSED
        A_TO_Z -> Z_TO_A
        ARTIST -> ARTIST_REVERSED
        ALBUM -> ALBUM_REVERSED
        RELEASE -> RELEASE_REVERSED
        else -> base
    }
}

/**
 * [items] in this order where it is one that groups by artist, album or release; as they
 * are for the others, which each page sorts its own way. Ties keep the list's own order.
 */
internal fun <T> ListOrder.grouped(items: List<T>, years: Map<String, Int>, song: (T) -> com.sonora.data.model.Song): List<T> {
    fun key(s: String?) = s?.trim()?.lowercase()?.takeIf(String::isNotEmpty)
    // Blank names go last; String comparison alone would put them first.
    val byName = Comparator<String?> { a, b -> when {
        a == b -> 0
        a == null -> 1
        b == null -> -1
        reversed -> b.compareTo(a)
        else -> a.compareTo(b)
    } }
    val byYear = Comparator<Int?> { a, b -> when {
        a == b -> 0
        a == null -> 1
        b == null -> -1
        reversed -> a.compareTo(b)
        else -> b.compareTo(a)
    } }
    if (this == ListOrder.DEFAULT_REVERSED) return items.asReversed()
    return when (base) {
        ListOrder.ARTIST -> items.sortedWith(compareBy(byName) { t: T -> key(song(t).artist) }.thenBy(byName) { t: T -> key(song(t).albumName) })
        ListOrder.ALBUM -> items.sortedWith(compareBy(byName) { t: T -> key(song(t).albumName) })
        ListOrder.RELEASE -> items.sortedWith(
            compareBy(byYear) { t: T -> song(t).albumId?.let(years::get)?.takeIf { it > 0 } }
                .thenBy(byName) { key(song(it).albumName) },
        )
        else -> items
    }
}

/**
 * The album years known so far, looking up those [songs] need while [order] is by release date.
 * The list sorts again as each one arrives.
 */
@Composable
internal fun rememberReleaseYears(order: ListOrder, songs: List<com.sonora.data.model.Song>): Map<String, Int> {
    val years by com.sonora.data.library.ReleaseYears.known.collectAsState()
    val context = androidx.compose.ui.platform.LocalContext.current
    LaunchedEffect(order.base, songs) {
        if (order.base == ListOrder.RELEASE) com.sonora.data.library.ReleaseYears.load(context, songs.map { it.albumId })
    }
    return years
}

/**
The sort menu for a list's songs, iOS-style: a rounded panel in the page's own
colours — it is composed inside the page's tint, so it wears them — with an
icon for each order and a check on the current one. The panel is a solid
colour from the page's scheme; nothing is blurred behind it.
 *
The panel is hosted in a dialog, as the song menu is: hosted in a dropdown,
its popup window stacked under the page's own window, and the glass bar drew
over the panel's top. A dialog opens above everything on the page.
 */
@Composable
internal fun ListSortMenu(
    expanded: Boolean,
    order: ListOrder,
    includeRecent: Boolean = true,
    onPick: (ListOrder) -> Unit,
    onDismiss: () -> Unit,
) {
    // Where the sort button sits on the screen. The menu's dialog has no anchor
    // of its own, so the button's place is read here: this layer is a child of
    // the same box as the button and reports that box's place in screen
    // coordinates, the way the song menu's anchor reports its own.
    val view = androidx.compose.ui.platform.LocalView.current
    var anchor by remember { mutableStateOf<androidx.compose.ui.geometry.Rect?>(null) }
    Box(
        Modifier.size(0.dp).onGloballyPositioned { c ->
            val parent = c.parentLayoutCoordinates ?: return@onGloballyPositioned
            val at = IntArray(2)
            view.rootView.getLocationOnScreen(at)
            anchor = parent.boundsInWindow().translate(at[0].toFloat(), at[1].toFloat())
        },
    )
    if (!expanded) return
    val button = anchor ?: return
    androidx.compose.ui.window.Dialog(
        onDismissRequest = onDismiss,
        properties = androidx.compose.ui.window.DialogProperties(
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        val dialogView = androidx.compose.ui.platform.LocalView.current
        // Undimmed, and no window animation of the system's: the panel simply
        // appears over the untouched page, as the dropdown's did.
        androidx.compose.runtime.SideEffect {
            (dialogView.parent as? androidx.compose.ui.window.DialogWindowProvider)?.window?.apply {
                setDimAmount(0f)
                setWindowAnimations(0)
            }
        }
        // Where this dialog's own window sits on the screen, to place the panel
        // where the button is (the song menu's own reckoning).
        var origin by remember { mutableStateOf<androidx.compose.ui.geometry.Offset?>(null) }
        Box(
            Modifier
                .fillMaxSize()
                .onGloballyPositioned { c ->
                    val at = IntArray(2)
                    dialogView.rootView.getLocationOnScreen(at)
                    origin = c.positionInWindow() + androidx.compose.ui.geometry.Offset(at[0].toFloat(), at[1].toFloat())
                }
                .pointerInput(Unit) { detectTapGestures { onDismiss() } },
        ) {
            val o = origin ?: return@Box
            val at = button.translate(-o.x, -o.y)
            // The panel grows a touch as it fades in, from the corner by the button.
            val grown = remember { androidx.compose.animation.core.Animatable(0.9f) }
            LaunchedEffect(Unit) { grown.animateTo(1f, androidx.compose.animation.core.tween(130)) }
            androidx.compose.ui.layout.Layout(
                content = {
                    androidx.compose.material3.Surface(
                        shape = AppShapes.extraLarge,
                        color = MaterialTheme.colorScheme.surfaceContainerHigh,
                        tonalElevation = 0.dp,
                        shadowElevation = 8.dp,
                        modifier = Modifier
                            .graphicsLayer {
                                scaleX = grown.value
                                scaleY = grown.value
                                alpha = grown.value
                                transformOrigin = androidx.compose.ui.graphics.TransformOrigin(1f, 0f)
                            }
                            .pointerInput(Unit) { detectTapGestures { } },
                    ) {
                        Column(Modifier.width(androidx.compose.foundation.layout.IntrinsicSize.Max).padding(vertical = 8.dp)) {
                            val options = ListOrder.entries.filter { !it.reversed && (includeRecent || it != ListOrder.RECENT) }
                            options.forEachIndexed { index, option ->
                                if (index > 0) androidx.compose.material3.HorizontalDivider(Modifier.padding(horizontal = 16.dp), color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.35f))
                                androidx.compose.material3.DropdownMenuItem(
                                    text = { Text(if (option == order.base) order.label else option.label, fontWeight = if (option == order.base) androidx.compose.ui.text.font.FontWeight.SemiBold else null) },
                                    leadingIcon = {
                                        Icon(
                                            when (option) {
                                                ListOrder.DEFAULT -> ImageVector.vectorResource(AppIcons.Reorder)
                                                ListOrder.RECENT -> ImageVector.vectorResource(AppIcons.History)
                                                ListOrder.A_TO_Z, ListOrder.Z_TO_A -> ImageVector.vectorResource(AppIcons.SortByAlpha)
                                                ListOrder.ARTIST -> ImageVector.vectorResource(AppIcons.Person)
                                                ListOrder.ALBUM -> ImageVector.vectorResource(AppIcons.Album)
                                                ListOrder.RELEASE -> ImageVector.vectorResource(AppIcons.Update)
                                                else -> ImageVector.vectorResource(AppIcons.Sort)
                                            },
                                            null,
                                            Modifier.size(20.dp),
                                        )
                                    },
                                    trailingIcon = if (option == order.base) ({ Text(if (order.reversed xor (order.base == ListOrder.RECENT || order.base == ListOrder.RELEASE)) "\u2193" else "\u2191") }) else null,
                                    onClick = { onPick(if (option == order.base) order.toggle() else option) },
                                )
                            }
                        }
                    }
                },
            ) { measurables, constraints ->
                val w = constraints.maxWidth
                val h = constraints.maxHeight
                val margin = 16.dp.roundToPx()
                val gap = 6.dp.roundToPx()
                val panel = measurables[0].measure(
                    androidx.compose.ui.unit.Constraints(maxWidth = w - 2 * margin, maxHeight = h - 2 * margin),
                )
                // Under the button, its end edge lined up with the button's, kept
                // inside the screen's margins; above the button when below has
                // no room (a bar at the screen's foot).
                val x = (at.right.roundToInt() - panel.width).coerceIn(margin, (w - margin - panel.width).coerceAtLeast(margin))
                var y = at.bottom.roundToInt() + gap
                if (y + panel.height > h - margin) y = (at.top.roundToInt() - gap - panel.height).coerceAtLeast(margin)
                layout(w, h) { panel.place(x, y) }
            }
        }
    }
}

/** "Playlist · 146 Tracks · 9h 48m": the kind, how many songs, and how long they run where that's known. */
internal fun listMeta(kind: String, songs: List<com.sonora.data.model.Song>): String {
    val count = "${songs.size} ${if (songs.size == 1) "Track" else "Tracks"}"
    val total = songs.sumOf { it.durationMillis() } / 1000
    val length = when {
        total <= 0 -> null
        total >= 3600 -> "${total / 3600}h ${(total % 3600) / 60}m"
        total >= 60 -> com.sonora.i18n.Tr.f("{0} min", total / 60)
        else -> "${total}s"
    }
    return listOfNotNull(kind, count, length).joinToString(" · ")
}

/**
 * A playlist's counts the way the Liked page says them: how many songs
 * and how long they run, with no kind word in front.
 */
internal fun playlistMeta(songs: List<com.sonora.data.model.Song>): String {
    val total = songs.sumOf { it.durationMillis() } / 1000
    val days = total / 86_400
    val hours = total % 86_400 / 3_600
    val minutes = total % 3_600 / 60
    val length = when {
        total <= 0 -> null
        days > 0 -> "${days}d ${hours}h ${minutes}m"
        hours > 0 -> "${hours}h ${minutes}m"
        else -> "${minutes}m"
    }
    return listOfNotNull(com.sonora.i18n.Tr.f("{0} songs", songs.size), length).joinToString(" • ")
}

/** Whether lists open with their cover across the top of the page (Settings › Full-screen playlist covers, or the Poster layout). */
@Composable
internal fun fullListCover(): Boolean =
    com.sonora.data.settings.AppSettings.ui.collectAsState().value.let { it.fullScreenListCover || it.pageLayout == com.sonora.data.settings.PageLayout.POSTER }


/**
 * The top of a playlist, album or Liked page, as Settings › Full-screen playlist covers asks.
 * On, [cover] runs across the whole top of the page and melts into it, with [info] (the name,
 * counts and buttons) over its fade. Off, the cover is framed and centred under the bar, with
 * a soft shadow, and [info] follows below it on the page's own background.
 */
@Composable
internal fun ListHero(
    cover: @Composable (Modifier) -> Unit,
    footPadding: androidx.compose.ui.unit.Dp = 0.dp,
    band: com.sonora.ui.components.RubberBandOverscroll? = null,
    listState: androidx.compose.foundation.lazy.LazyListState? = null,
    info: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit,
) {
    // The colour the buttons take when Settings › Page buttons asks for the accent.
    val accent = LocalListAccent.current
    // Beside the songs (a tablet on its side, see ListPageList): the framed cover
    // over the name and buttons, all in the column at the page's start.
    if (LocalListSide.current) {
        Column(
            Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.statusBars)
                .padding(top = 64.dp, start = 28.dp, end = 20.dp, bottom = 24.dp + footPadding),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            val frame = AppShapes.medium
            Box(
                Modifier.fillMaxWidth().widthIn(max = SIDE_COVER_MAX).aspectRatio(1f)
                    .shadow(22.dp, frame, ambientColor = Color.Black.copy(alpha = 0.3f), spotColor = Color.Black.copy(alpha = 0.3f))
                    .clip(frame),
            ) { cover(Modifier.fillMaxSize()) }
            Spacer(Modifier.height(22.dp))
            HeaderButtonsScope(rememberHeaderBackdrop(null), accent) { info() }
        }
        return
    }
    val spread = com.sonora.ui.currentPageSpread()
    // A large screen with the framed cover: the cover at the start and the name, counts and
    // buttons beside it, so the songs start well up the page rather than under a cover as
    // wide as the page.
    if (spread != com.sonora.ui.PageSpread.PHONE && !fullListCover()) {
        androidx.compose.foundation.layout.BoxWithConstraints(
            Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.statusBars)
                .padding(top = 64.dp, start = 24.dp, end = 24.dp, bottom = 12.dp + footPadding),
        ) {
            val side = (maxWidth * ROW_COVER_SHARE).coerceIn(ROW_COVER_MIN, ROW_COVER_MAX)
            Row(verticalAlignment = Alignment.CenterVertically) {
                val frame = AppShapes.medium
                Box(
                    Modifier.size(side)
                        .shadow(22.dp, frame, ambientColor = Color.Black.copy(alpha = 0.3f), spotColor = Color.Black.copy(alpha = 0.3f))
                        .clip(frame),
                ) { cover(Modifier.fillMaxSize()) }
                Spacer(Modifier.width(24.dp))
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.Start) {
                    androidx.compose.runtime.CompositionLocalProvider(LocalHeroTextAlign provides TextAlign.Start) {
                        HeaderButtonsScope(rememberHeaderBackdrop(null), accent) { info() }
                    }
                }
            }
        }
        return
    }
    if (fullListCover()) {
        val heroHeight = collectionHeroHeight()
        // The cover drifts down at a fraction of the scroll, so the list rises
        // over it little by little instead of the two moving as one piece.
        val still = com.sonora.data.settings.AppSettings.ui.collectAsState().value.reduceAnimation
        val drift: androidx.compose.ui.graphics.GraphicsLayerScope.() -> Unit = {
            if (!still && listState != null && listState.firstVisibleItemIndex == 0) {
                translationY = listState.firstVisibleItemScrollOffset * LIST_PARALLAX
            }
        }
        // The cover is recorded on its own, as it is drawn (drifting, stretched by a pull, melting
        // away), and the buttons over it are drawn beside that box rather than inside it, so
        // their glass bends the cover and the page's wash under it (see PageButtons.kt).
        val picture = rememberLayerBackdrop()
        val behind = rememberHeaderBackdrop(picture)
        Box(Modifier.fillMaxWidth().height(heroHeight)) {
            // The cover melts into the page behind it, with no edge where it ends. On a wide
            // window it runs on under the rail to the window's edges (the list it's in is laid
            // out as wide, see ListPageList); the name and buttons stay over the page.
            Box(Modifier.fillMaxSize().pageBleed().recordHeaderPicture(picture, behind).pinnedToTop(band).meltIntoPage()) {
                cover(Modifier.fillMaxSize().graphicsLayer(drift))
                // A shade at the very top, so the back button reads on any cover.
                Box(
                    Modifier.fillMaxWidth().height(96.dp)
                        .background(Brush.verticalGradient(listOf(Color.Black.copy(alpha = 0.28f), Color.Transparent))),
                )
            }
            HeaderButtonsScope(behind, accent) {
                Column(
                    Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(horizontal = 24.dp).padding(bottom = footPadding),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    content = info,
                )
            }
        }
    } else {
        Column(
            Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.statusBars)
                .padding(top = 64.dp, start = 24.dp, end = 24.dp, bottom = footPadding),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            val frame = AppShapes.medium
            Box(
                Modifier.fillMaxWidth(FRAMED_COVER_WIDTH).aspectRatio(1f)
                    .shadow(22.dp, frame, ambientColor = Color.Black.copy(alpha = 0.3f), spotColor = Color.Black.copy(alpha = 0.3f))
                    .clip(frame),
            ) { cover(Modifier.fillMaxSize()) }
            Spacer(Modifier.height(22.dp))
            // Under the framed cover the buttons sit on the page's own background, so that is all their glass bends.
            HeaderButtonsScope(rememberHeaderBackdrop(null), accent) { info() }
        }
    }
}

/** How much of the page's width a framed cover takes, with Full-screen playlist covers off. */
private const val FRAMED_COVER_WIDTH = 0.68f

/** The cover beside the name in a large screen's header row: its share of the page, and its bounds. */
private const val ROW_COVER_SHARE = 0.34f
private val ROW_COVER_MIN = 168.dp
private val ROW_COVER_MAX = 280.dp

/** The largest the cover gets in the column beside the songs. */
private val SIDE_COVER_MAX = 400.dp

/** The share of the page the header's column takes beside the songs, and its bounds. */
private const val SIDE_COLUMN_SHARE = 0.4f
private val SIDE_COLUMN_MIN = 280.dp
private val SIDE_COLUMN_MAX = 440.dp

/** Set inside [ListPageList]'s column beside the songs, where [ListHero] draws its side shape. */
internal val LocalListSide = androidx.compose.runtime.compositionLocalOf { false }

/** How a list hero's name and counts line up: centred under a cover, at the start beside one. */
internal val LocalHeroTextAlign = androidx.compose.runtime.compositionLocalOf { TextAlign.Center }

/**
 * A list page's songs with its [header] (the hero) as the list's first row,
 * as on a phone; on a tablet held sideways (see [PageSpread.SIDE_BY_SIDE])
 * the header stands in a column at the page's start instead, still while
 * the songs scroll beside it. [searching] takes the header out of the list
 * while a search shows its results there; beside the songs it stays.
 * Everything else is the LazyColumn's own.
 */
@Composable
internal fun ListPageList(
    state: LazyListState,
    contentPadding: PaddingValues,
    modifier: Modifier = Modifier,
    band: com.sonora.ui.components.RubberBandOverscroll? = null,
    searching: Boolean = false,
    headerKey: String = "header",
    header: (@Composable () -> Unit)?,
    content: LazyListScope.() -> Unit,
) {
    if (com.sonora.ui.currentPageSpread() != com.sonora.ui.PageSpread.SIDE_BY_SIDE) {
        // As wide as the window on a wide one, its rows padded back into the page, so the
        // hero's cover can run on under the rail without the list clipping it.
        LazyColumn(state = state, overscrollEffect = band, contentPadding = com.sonora.ui.rememberBleedPadding(contentPadding), modifier = modifier.pageBleed()) {
            if (header != null && !searching) item(key = headerKey) { header() }
            content()
        }
        return
    }
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
        val sideWidth = (maxWidth * SIDE_COLUMN_SHARE).coerceIn(SIDE_COLUMN_MIN, SIDE_COLUMN_MAX)
        Row(Modifier.fillMaxSize()) {
            Column(
                Modifier.width(sideWidth).fillMaxHeight()
                    .verticalScroll(androidx.compose.foundation.rememberScrollState()),
            ) {
                if (header != null) androidx.compose.runtime.CompositionLocalProvider(LocalListSide provides true) { header() }
            }
            // The songs start under the page's top bar; a search's own header pads them itself.
            val top = if (searching) 0.dp else WindowInsets.statusBars.asPaddingValues().calculateTopPadding() + 64.dp
            val direction = androidx.compose.ui.platform.LocalLayoutDirection.current
            LazyColumn(
                state = state,
                overscrollEffect = band,
                contentPadding = PaddingValues(
                    start = contentPadding.calculateStartPadding(direction),
                    end = contentPadding.calculateEndPadding(direction),
                    top = contentPadding.calculateTopPadding() + top,
                    bottom = contentPadding.calculateBottomPadding(),
                ),
                modifier = modifier.weight(1f),
                content = content,
            )
        }
    }
}
