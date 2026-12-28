package com.sonora.ui.player

import com.sonora.ui.theme.AppShapes

import com.sonora.ui.components.tipAnchor
import com.sonora.data.connect.meant
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.layout.onSizeChanged
import android.content.ClipData
import android.content.res.Configuration
import android.content.ClipboardManager
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.foundation.layout.statusBarsIgnoringVisibility
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.systemBarsIgnoringVisibility
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import com.sonora.ui.theme.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import com.sonora.ui.theme.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.zIndex
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import com.sonora.data.LogExport
import com.sonora.data.covers.AlbumCovers
import com.sonora.data.library.LibraryStore
import com.sonora.data.model.ROW_ART_PX
import com.sonora.data.model.Song
import com.sonora.data.model.artworkAt
import com.sonora.data.settings.AppSettings
import com.sonora.data.settings.InterfaceSettings
import com.sonora.data.settings.PlayerStyle
import com.sonora.data.settings.RemixPreset
import com.sonora.data.settings.SoundSettings
import com.sonora.data.settings.ThemeSettings
import com.sonora.data.together.Together
import com.sonora.playback.AudioFormatInfo
import com.sonora.playback.PlaybackRequests
import com.sonora.ui.LyricsState
import com.sonora.ui.PlayerViewModel
import com.sonora.ui.components.Artwork
import com.sonora.ui.components.FloatingDialog
import com.sonora.ui.components.LocalBackdrop
import com.sonora.ui.components.LocalHazeState
import com.sonora.ui.components.LocalSongMenu
import com.sonora.ui.components.MarqueeText
import com.sonora.ui.components.MenuRow
import com.sonora.ui.components.SheetButton
import com.sonora.ui.components.SongMenuSheet
import com.sonora.ui.components.glass
import com.sonora.ui.theme.PlayerTheme
import com.sonora.ui.theme.rememberArtworkSeed
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.components.posterGlass

@Composable
internal fun LyricsOffsetDialog(videoId: String, autoMs: Long, onDismiss: () -> Unit) {
    val lyrics by AppSettings.lyrics.collectAsState()
    val manual = lyrics.offsets[videoId]
    val ms = manual ?: autoMs

    // A chosen 0 is kept when there's an automatic shift it overrides.
    fun set(v: Long) =
        AppSettings.setLyricsOffset(videoId, v.coerceIn(-10_000, 10_000), keepZero = autoMs != 0L)
    FloatingDialog(
        onDismissRequest = onDismiss,
        title = { Text(com.sonora.ui.theme.tr("Lyrics offset")) },
        text = {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(
                    when {
                        ms == 0L -> "In step"
                        ms > 0 -> "%.1f s earlier".format(ms / 1000f)
                        else -> "%.1f s later".format(-ms / 1000f)
                    },
                    style = MaterialTheme.typography.headlineSmall,
                )
                if (manual == null && autoMs != 0L) {
                    Text(
                        "Set to match the other lyrics sources",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                }
                Text(
                    "Earlier if the words come after the singing, later if they come before.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.padding(vertical = 12.dp),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(
                        -500L to "−0.5",
                        -100L to "−0.1",
                        100L to "+0.1",
                        500L to "+0.5"
                    ).forEach { (step, label) ->
                        OutlinedButton(
                            onClick = { set(ms + step) },
                            contentPadding = PaddingValues(horizontal = 12.dp)
                        ) { Text(label) }
                    }
                }
            }
        },
        confirmButton = { SheetButton("Done", onClick = onDismiss, closes = true) },
        dismissButton = {
            SheetButton(
                "Reset",
                onClick = { AppSettings.setLyricsOffset(videoId, 0) })
        },
    )
}

/** Title and artist with the heart and "…" glass buttons on the right. */
@Composable
internal fun RowScope.TitleRow(
    song: Song,
    liked: Boolean,
    onLike: () -> Unit,
    onMore: () -> Unit,
    compact: Boolean = false,
    /** The title on up to two lines, cut with an ellipsis, rather than one scrolling line: for a slot too narrow for a scrolling title to be read, where i... */
    wrapTitle: Boolean = false,
    /** A tap anywhere on the title and artist does this instead of opening the song sheet or an artist: the header over the lyrics and queue, where it bri... */
    onTap: (() -> Unit)? = null,
) {
    val apple = AppSettings.ui.collectAsState().value.playerStyle == PlayerStyle.APPLE_MUSIC
    // The Poster layout keeps a heavier title and a clear-glass menu.
    val poster = com.sonora.ui.components.posterLayout()
    Column(Modifier.weight(1f).then(if (onTap != null) Modifier.quietTap("Expand the cover", onTap) else Modifier)) {
        // In the player, a tap on the title or an artist opens the song sheet, which leads on to
        // the album and each artist. Elsewhere the title opens its album, and the artist their page.
        val menu = LocalSongMenu.current.takeIf { onTap == null }
        val songSheet = LocalSongSheet.current.takeIf { onTap == null }
        // Its album id when the song carries one, else the album is looked up on the tap.
        val openAlbum: (() -> Unit)? = when {
            songSheet != null -> songSheet
            menu == null || song.videoId.startsWith("local:") -> null
            song.albumId != null -> ({ menu.openAlbum(song.albumId!!) })
            menu.viewAlbum != null -> ({ menu.viewAlbum.invoke(song) })
            else -> null
        }
        val titleTap = Modifier.fillMaxWidth().then(
            if (openAlbum != null) Modifier.quietTap(if (songSheet != null) "Song info" else "Open album", openAlbum) else Modifier
        )
        if (wrapTitle) Text(
            song.title,
            titleTap,
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        ) else MarqueeText(
            song.title,
            titleTap,
            style = when {
                poster && !compact -> MaterialTheme.typography.headlineMedium.copy(
                    fontWeight = FontWeight.Black,
                    letterSpacing = (-0.3).sp
                )

                apple -> MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.Bold)
                compact -> MaterialTheme.typography.titleLarge
                else -> MaterialTheme.typography.headlineSmall
            },
        )
        // Each artist's name opens their own page; in the player, the whole line opens the song sheet.
        val named = menu?.viewArtistNamed?.takeIf { !song.videoId.startsWith("local:") && songSheet == null }
        val sheetTap = if (songSheet != null) Modifier.quietTap("Song info", songSheet) else Modifier
        com.sonora.ui.components.ArtistLinks(
            song.artist,
            onArtist = named?.let { open -> { name: String -> open(song, name) } },
            explicit = song.isExplicit == true,
            style = if (apple) MaterialTheme.typography.titleLarge.copy(color = MaterialTheme.colorScheme.onSurfaceVariant)
            else MaterialTheme.typography.titleMedium,
            modifier = sheetTap,
        )
    }
    Spacer(Modifier.width(10.dp))
    if (apple) StarButton(liked, song.thumbnailUrl, onLike) else HeartButton(
        liked,
        song.thumbnailUrl,
        onLike
    )
    Spacer(Modifier.width(10.dp))
    Box(
        Modifier.size(46.dp)
            .then(
                if (poster) Modifier.posterGlass(CircleShape)
                else Modifier.clip(CircleShape).background(
                    if (apple) Color.White.copy(alpha = 0.14f) else LocalContentColor.current.copy(
                        alpha = PLAYER_BUTTON_TINT
                    )
                ),
            )
            .clickable(onClick = onMore),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            ImageVector.vectorResource(AppIcons.MoreHoriz),
            "More",
            Modifier.size(if (apple) 24.dp else 26.dp)
        )
    }
}

@Composable
internal fun TitleRow(
    song: Song,
    liked: Boolean,
    onLike: () -> Unit,
    onMore: () -> Unit,
    modifier: Modifier = Modifier
) {
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        TitleRow(song, liked, onLike, onMore, compact = false)
    }
}

/** The title row travelling with the cover between [big] and [small] (root bounds), [q] being how far toward the small one. */
@Composable
internal fun TitleFlight(
    song: Song, liked: Boolean, bigTitle: androidx.compose.ui.geometry.Rect,
    big: androidx.compose.ui.geometry.Rect, small: androidx.compose.ui.geometry.Rect,
    q: () -> Float, origin: androidx.compose.ui.geometry.Offset,
    onLike: () -> Unit, onMore: () -> Unit,
) {
    val sideGap = with(LocalDensity.current) { 14.dp.toPx() }
    val under = bigTitle.top - big.bottom

    // How far round to the cover's side: none for the first half, eased in over the rest.
    fun side(q: Float) = ((q - 0.5f) / 0.5f).coerceIn(0f, 1f).let { it * it * (3f - 2f * it) }
    fun lerp(a: Float, b: Float, t: Float) = a + (b - a) * t
    Box(
        Modifier.layout { measurable, _ ->
            val k = q()
            val s = side(k)
            val left = lerp(big.left, small.left, k)
            val top = lerp(big.top, small.top, k)
            val right = lerp(big.right, small.right, k)
            val bottom = lerp(big.bottom, small.bottom, k)
            val width =
                lerp(bigTitle.width, bigTitle.right - small.right - sideGap, s).coerceAtLeast(0f)
            val placeable =
                measurable.measure(androidx.compose.ui.unit.Constraints.fixedWidth(width.toInt()))
            val x = lerp(lerp(bigTitle.left, small.left, k), right + sideGap, s)
            // An edge-to-edge cover runs on behind the title; shrinking, the title soon
            // clears it rather than staying tucked under its foot.
            val gap = lerp(under, maxOf(under, sideGap), (k * 3f).coerceAtMost(1f))
            val y = lerp(bottom + gap, (top + bottom) / 2f - placeable.height / 2f, s)
            layout(placeable.width, placeable.height) {
                placeable.place((x - origin.x).toInt(), (y - origin.y).toInt())
            }
        },
    ) {
        Row(
            Modifier.fillMaxWidth().align(Alignment.CenterStart)
                .graphicsLayer { alpha = 1f - side(q()) },
            verticalAlignment = Alignment.CenterVertically
        ) {
            TitleRow(song, liked, onLike = onLike, onMore = onMore, compact = false)
        }
        Row(
            Modifier.fillMaxWidth().align(Alignment.CenterStart)
                .graphicsLayer { alpha = side(q()) }, verticalAlignment = Alignment.CenterVertically
        ) {
            TitleRow(song, liked, onLike = onLike, onMore = onMore, compact = true)
        }
    }
}

/** Apple Music's favourite: a star in a soft round button that fills in red. */
@Composable
private fun StarButton(liked: Boolean, artworkUrl: String?, onClick: () -> Unit) {
    // Filled, it takes the cover's colour; Apple's red until the cover has one.
    val likeColor = rememberCoverLikeColor(artworkUrl, fallback = com.sonora.ui.theme.SonoraColors.LikeStarFallback)
    val haptics = com.sonora.ui.components.rememberHaptics()
    val still = AppSettings.ui.collectAsState().value.reduceAnimation
    val pop = remember { androidx.compose.animation.core.Animatable(1f) }
    var pops by remember { mutableStateOf(0) }
    LaunchedEffect(pops) {
        if (pops == 0 || still) return@LaunchedEffect
        pop.snapTo(0.7f)
        pop.animateTo(
            1f,
            androidx.compose.animation.core.spring(dampingRatio = 0.4f, stiffness = 500f)
        )
    }
    Box(
        Modifier.size(46.dp)
            // The Poster layout's clear glass, like the menu beside it.
            .then(
                if (com.sonora.ui.components.posterLayout()) Modifier.posterGlass(CircleShape) else Modifier.clip(
                    CircleShape
                ).background(Color.White.copy(alpha = 0.14f))
            )
            .clickable(
                indication = com.sonora.ui.components.FocusRing(CircleShape),
                interactionSource = null
            ) {
                haptics.pattern(if (liked) com.sonora.ui.components.Haptics.Pattern.OFF else com.sonora.ui.components.Haptics.Pattern.LIKE)
                if (!liked) pops++
                onClick()
            },
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            if (liked) ImageVector.vectorResource(AppIcons.Star) else ImageVector.vectorResource(
                AppIcons.StarBorder
            ),
            if (liked) "Remove from Liked" else "Favourite",
            Modifier.size(24.dp).graphicsLayer { scaleX = pop.value; scaleY = pop.value },
            tint = if (liked) likeColor else LocalContentColor.current
        )
    }
}

/** The filled heart's colour until (or unless) the cover gives one. */
internal val LIKE_FALLBACK = com.sonora.ui.theme.SonoraColors.LikeHeartFallback

/** How strongly the like and more buttons beside the title tint what's behind them. */
private const val PLAYER_BUTTON_TINT = 0.14f

/** The heart pops when tapped on. */
@Composable
private fun HeartButton(liked: Boolean, artworkUrl: String?, onClick: () -> Unit) {
    // Filled, it takes the cover's colour; the usual pink until the cover has one.
    val likeColor = rememberCoverLikeColor(artworkUrl, fallback = LIKE_FALLBACK)
    val haptics = com.sonora.ui.components.rememberHaptics()
    val still = AppSettings.ui.collectAsState().value.reduceAnimation
    val interactions =
        remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val scale by androidx.compose.animation.core.animateFloatAsState(
        if (pressed && !still) 0.94f else 1f,
        tween(if (still) 0 else 140), label = "heartPress",
    )
    // A small burst of hearts and sparks each time the button likes a song.
    val burst = remember { androidx.compose.animation.core.Animatable(1f) }
    var bursts by remember { mutableStateOf(0) }
    val pop = remember { androidx.compose.animation.core.Animatable(1f) }
    LaunchedEffect(bursts) {
        if (bursts == 0) return@LaunchedEffect
        launch {
            pop.snapTo(0.7f); pop.animateTo(
            1f,
            androidx.compose.animation.core.spring(dampingRatio = 0.4f, stiffness = 500f)
        )
        }
        burst.snapTo(0f)
        burst.animateTo(1f, tween(720, easing = androidx.compose.animation.core.LinearEasing))
    }
    // The burst in the heart's own colour and paler shades of it.
    val burstColors = listOf(
        likeColor,
        androidx.compose.ui.graphics.lerp(likeColor, Color.White, 0.35f),
        androidx.compose.ui.graphics.lerp(likeColor, Color.White, 0.65f),
        MaterialTheme.colorScheme.primary
    )
    Box(Modifier.size(46.dp), contentAlignment = Alignment.Center) {
        Box(
            Modifier.size(46.dp).graphicsLayer { scaleX = scale; scaleY = scale }
                // A wash of the player's own ink, so the song's colour shows through rather than a grey disc.
                // The Poster layout's clear glass, like the menu beside it.
                .then(
                    if (com.sonora.ui.components.posterLayout()) Modifier.posterGlass(CircleShape)
                    else Modifier.clip(CircleShape)
                        .background(LocalContentColor.current.copy(alpha = PLAYER_BUTTON_TINT))
                )
                .clickable(
                    interactionSource = interactions,
                    indication = com.sonora.ui.components.FocusRing(CircleShape)
                ) {
                    haptics.pattern(if (liked) com.sonora.ui.components.Haptics.Pattern.OFF else com.sonora.ui.components.Haptics.Pattern.LIKE)
                    if (!liked && !still) bursts++
                    onClick()
                },
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                if (liked) ImageVector.vectorResource(AppIcons.Favorite) else ImageVector.vectorResource(
                    AppIcons.FavoriteBorder
                ),
                if (liked) "Remove from Liked" else "Like",
                Modifier.size(24.dp).graphicsLayer { scaleX = pop.value; scaleY = pop.value },
                tint = if (liked) likeColor else LocalContentColor.current
            )
        }
        // Drawn past the button's edges, over whatever is around it.
        if (burst.value < 1f) LikeBurst(
            burst.value,
            bursts,
            burstColors,
            Modifier.requiredSize(150.dp)
        )
    }
}

/** The burst at [t] (0 to 1): small hearts and sparks flying out from the button's middle on slightly different paths, growing then shrinking as they... */
@Composable
internal fun LikeBurst(t: Float, seed: Int, colors: List<Color>, modifier: Modifier) {
    val heart = remember {
        androidx.compose.ui.graphics.Path().apply {
            moveTo(0f, 0.9f)
            cubicTo(-1.45f, -0.05f, -0.8f, -1.15f, 0f, -0.42f)
            cubicTo(0.8f, -1.15f, 1.45f, -0.05f, 0f, 0.9f)
            close()
        }
    }
    val pieces = remember(seed) {
        val r = kotlin.random.Random(seed * 7919 + 13)
        List(14) { i ->
            floatArrayOf(
                (i / 14f) * 2f * Math.PI.toFloat() + r.nextFloat() * 0.35f, // angle
                0.7f + r.nextFloat() * 0.6f, // how far
                0.6f + r.nextFloat() * 0.7f, // size
                if (i % 3 == 0) 0f else 1f, // spark or heart
                r.nextFloat() * 0.12f, // late start
            )
        }
    }
    androidx.compose.foundation.Canvas(modifier) {
        val c = center
        pieces.forEachIndexed { i, p ->
            val local = ((t - p[4]) / (1f - p[4])).coerceIn(0f, 1f)
            if (local <= 0f) return@forEachIndexed
            val out = 1f - (1f - local) * (1f - local) * (1f - local)
            val dist = 58.dp.toPx() * p[1] * out
            // A little drift upward, like they float.
            val x = c.x + kotlin.math.cos(p[0]) * dist
            val y = c.y + kotlin.math.sin(p[0]) * dist - 10.dp.toPx() * out
            val grow = if (local < 0.3f) local / 0.3f else 1f - (local - 0.3f) / 0.7f
            val alpha = (1f - local * local).coerceIn(0f, 1f)
            val color = colors[i % colors.size].copy(alpha = alpha)
            if (p[3] == 0f) {
                drawCircle(
                    color,
                    2.5.dp.toPx() * p[2] * (0.4f + grow),
                    androidx.compose.ui.geometry.Offset(x, y)
                )
            } else {
                val size = 6.dp.toPx() * p[2] * (0.3f + 0.9f * grow)
                withTransform({
                    translate(x, y)
                    rotate(
                        (p[0] * 57.3f + 90f) * 0.15f,
                        pivot = androidx.compose.ui.geometry.Offset.Zero
                    )
                    scale(size, size, pivot = androidx.compose.ui.geometry.Offset.Zero)
                }) { drawPath(heart, color) }
            }
        }
    }
}

/** Narrows what it's on to its height, centred, when that's the smaller side, so a cover sized by its width still fits a short space whole. */
internal fun Modifier.fitSquare(): Modifier = layout { measurable, constraints ->
    val side = minOf(constraints.maxWidth, constraints.maxHeight)
    val placeable = measurable.measure(
        constraints.copy(
            minWidth = minOf(constraints.minWidth, side),
            maxWidth = side
        )
    )
    val width = constraints.maxWidth
    val height = placeable.height.coerceIn(constraints.minHeight, constraints.maxHeight)
    layout(width, height) {
        placeable.place(
            (width - placeable.width) / 2,
            (height - placeable.height) / 2
        )
    }
}

/** The widest the upright player's column gets on a large screen. */
internal val UPRIGHT_MAX_WIDTH = 600.dp

/** Below this window height the docked player drops the lyric line, volume and output name. */
internal val DOCKED_ROOMY_HEIGHT = 720.dp

/** Room kept at the top of the cover page for the "Playing from" line over it. */
internal val STATUS_ROOM = 40.dp

/** Shows [content] while [open] holds, reading it here only: a sheet's flag read in the player's own body made the whole player (a few thousand lines... */
@Composable
internal fun SheetSlot(open: androidx.compose.runtime.State<Boolean>, content: @Composable () -> Unit) {
    if (open.value) content()
}

/** How far the grab pill drifts down as the lyrics or queue come in. */
internal val PILL_DRIFT = 3.dp

/** How long the lyrics view goes untouched before the controls slide away. */
internal const val LYRICS_FOCUS_MS = 5_000L
internal val CANVAS_TITLE_FOOT = 28.dp

/** Mini player wired to the view model; the bottom bar places and sizes it. */
@Composable
fun MiniPlayerBar(
    vm: PlayerViewModel,
    onExpand: () -> Unit,
    modifier: Modifier = Modifier,
    inline: Boolean = false,
    replica: Boolean = false
) {
    val song by vm.currentSong.collectAsState()
    val isPlaying by vm.isPlaying.collectAsState()
    val isBuffering by vm.isBuffering.collectAsState()
    val hasNext by vm.hasNext.collectAsState()
    val hasPrevious by vm.hasPrevious.collectAsState()
    val duration by vm.durationMs.collectAsState()
    val isLiveStation by vm.isLiveStation.collectAsState()
    val haptics = com.sonora.ui.components.rememberHaptics()
    val remote by com.sonora.data.connect.Connect.controlling.collectAsState()
    remote?.let { device -> RemoteMiniPlayer(device, onExpand, modifier, inline, replica); return }
    val s = song ?: return
    val position = rememberPlaybackPosition(vm)
    MiniPlayer(
        song = s,
        isPlaying = isPlaying,
        isBuffering = isBuffering,
        hasNext = hasNext,
        hasPrevious = hasPrevious,
        progress = { if (isLiveStation) 1f else if (duration > 0) position().toFloat() / duration else 0f },
        onTogglePlay = {
            haptics.pattern(if (isPlaying) com.sonora.ui.components.Haptics.Pattern.PAUSE else com.sonora.ui.components.Haptics.Pattern.PLAY)
            vm.togglePlayPause()
        },
        onNext = { haptics.pattern(com.sonora.ui.components.Haptics.Pattern.NEXT); vm.skipNext() },
        onPrevious = { haptics.pattern(com.sonora.ui.components.Haptics.Pattern.PREVIOUS); vm.skipPrevious() },
        onClick = onExpand,
        onDismiss = { vm.dismiss() },
        modifier = modifier,
        inline = inline,
        replica = replica,
        isLive = isLiveStation,
    )
}

/** The mini player while another of the person's devices plays: its song, "Playing on" it in place of the artist, and its buttons acting there. */
@Composable
private fun RemoteMiniPlayer(
    device: com.sonora.data.connect.Device,
    onExpand: () -> Unit,
    modifier: Modifier,
    inline: Boolean,
    replica: Boolean
) {
    val state = device.state ?: return
    val track = state.track
    val name = device.name.ifBlank { com.sonora.i18n.Tr.t("another device") }
    val song = (track?.toSong() ?: com.sonora.data.model.Song(
        "",
        com.sonora.i18n.Tr.t("Something of its own"),
        "",
        null
    ))
        .copy(artist = com.sonora.i18n.Tr.f("Playing on {0}", name))
    val length = track?.lengthMs ?: 0L
    val haptics = com.sonora.ui.components.rememberHaptics()
    MiniPlayer(
        song = song,
        // Meant to play there, a stall shown as one rather than as paused.
        isPlaying = state.meant,
        isBuffering = state.meant && !state.playing,
        hasNext = true,
        progress = {
            if (length > 0) (device.positionAt(System.currentTimeMillis())
                .toFloat() / length).coerceIn(0f, 1f) else 0f
        },
        onTogglePlay = { haptics.tick(); com.sonora.data.connect.Connect.togglePlayPause() },
        onNext = { haptics.tick(); com.sonora.data.connect.Connect.skipNext() },
        onPrevious = { haptics.tick(); com.sonora.data.connect.Connect.skipPrevious() },
        onClick = onExpand,
        onDismiss = { if (state.meant) com.sonora.data.connect.Connect.togglePlayPause() },
        modifier = modifier,
        inline = inline,
        replica = replica,
    )
}

/** Shown where "Playing from" goes while in a room: whose room, and how many are in. */
@Composable
internal fun TogetherPill(room: Together.Room, onClick: () -> Unit) {
    AssistChip(
        onClick = onClick,
        label = {
            Text(
                when {
                    room.hosting -> com.sonora.i18n.Tr.f(
                        "Your room · {0} listening",
                        room.members.size
                    )

                    room.holding -> com.sonora.i18n.Tr.f(
                        "Paused for you · {0}",
                        room.hostName ?: com.sonora.i18n.Tr.t("room")
                    )

                    room.phase == Together.Phase.Live -> com.sonora.i18n.Tr.f(
                        "With {0} · {1} listening",
                        room.hostName ?: com.sonora.i18n.Tr.t("the host"),
                        room.members.size
                    )

                    else -> "Listening together"
                },
            )
        },
        leadingIcon = {
            Icon(
                ImageVector.vectorResource(AppIcons.Groups),
                null,
                Modifier.size(18.dp)
            )
        },
        colors = AssistChipDefaults.assistChipColors(
            containerColor = MaterialTheme.colorScheme.primaryContainer,
            labelColor = MaterialTheme.colorScheme.onPrimaryContainer,
            leadingIconContentColor = MaterialTheme.colorScheme.onPrimaryContainer,
        ),
    )
}

/** Brings what it's on into focus as it appears: from a soft blur and a touch smaller to sharp, over half a second. */
@Composable
internal fun Modifier.focusIn(animate: Boolean): Modifier {
    val v = remember { androidx.compose.animation.core.Animatable(if (animate) 0f else 1f) }
    LaunchedEffect(Unit) { if (animate) v.animateTo(1f, tween(200, easing = FastOutSlowInEasing)) }
    // Everything is read while drawing, so the page itself isn't recomposed on each frame.
    return this.graphicsLayer {
        val t = v.value
        val s = 0.96f + 0.04f * t
        scaleX = s; scaleY = s
        val radius = (1f - t) * 2.dp.toPx()
        renderEffect =
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.S && radius > 0.5f)
                androidx.compose.ui.graphics.BlurEffect(
                    radius,
                    radius,
                    androidx.compose.ui.graphics.TileMode.Decal
                ) else null
        clip = false
    }
}


/** The cover flying between the small one in the lyrics or queue header and the full cover. */
/** How far a swipe goes to carry the cover page all the way. */
internal val COVER_LIFT_TRAVEL = 300.dp
/** How much the cover page rises, shrinks and fades at the end of that swipe. */
/** How long the cover page and the lists take to trade places, BitChord's 420ms. */
internal const val PANE_SWITCH_MS = 420

/** How long after the player settles the lists are built out of sight, ready for the first swipe. */
internal const val LISTS_PREWARM_MS = 900L

/** How often the lyrics, kept built behind the cover, catch up with the song. */
internal const val HIDDEN_LYRICS_STEP_MS = 1_000L
internal const val COVER_LIFT_RISE = 0.18f
internal const val COVER_LIFT_SHRINK = 0.1f
internal const val COVER_LIFT_FADE = 0.55f

/** Long enough for the cover page's exit to finish before its lift is put back. */
internal const val COVER_LIFT_RESET_MS = 600L

/** Is hit by every touch on it, and passes each on untouched. */
internal suspend fun androidx.compose.ui.input.pointer.PointerInputScope.holdTouches() {
    awaitPointerEventScope {
        while (true) awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial)
    }
}

internal class PaneFlight {
    var from by mutableStateOf<androidx.compose.ui.geometry.Rect?>(null)
        private set
    var toSmall by mutableStateOf(false)
        private set
    var active by mutableStateOf(false)
        private set

    /** Bumped for each flight, so the runner starts again. */
    var runs by mutableStateOf(0)
        private set
    val t = androidx.compose.animation.core.Animatable(0f)

    /** Where the runner picks up: 0 for a tap, wherever the finger let go for a swipe. */
    var startAt by androidx.compose.runtime.mutableFloatStateOf(0f)
        private set

    /** Whether the runner has taken over this flight, [t] set to [startAt]. */
    var primed by mutableStateOf(false)

    /** How far the cover has flown: the finger's pull, the runner's once it has picked up, and until then where it starts. */
    val progress: Float
        get() = when {
            following -> pull
            primed -> t.value
            else -> startAt
        }

    /** Where the header's small cover sat when last shown, for a swipe up before it's back. */
    var lastSmall: androidx.compose.ui.geometry.Rect? = null

    /** True while a finger moves the cover itself, [pull] (0..1) being how far toward the header. */
    var following by mutableStateOf(false)
    var pull by androidx.compose.runtime.mutableFloatStateOf(0f)

    /** Pixels of swipe from the full cover to the header. */
    var travel = 1f
        private set

    fun start(
        from: androidx.compose.ui.geometry.Rect,
        toSmall: Boolean,
        destination: androidx.compose.ui.geometry.Rect? = null
    ) {
        this.from = from
        this.toSmall = toSmall
        this.home = destination
        startAt = 0f
        primed = false
        following = false
        active = true
        com.sonora.ui.components.PlayerMorph.flying = true
        runs++
    }

    /** Where a swipe is carrying the cover: the header's cover, measured or worked out. */
    var home: androidx.compose.ui.geometry.Rect? = null
        private set

    /** The full cover swiped up to [p] of the way, from its place at [from] toward [home]. */
    fun follow(
        from: androidx.compose.ui.geometry.Rect,
        home: androidx.compose.ui.geometry.Rect,
        p: Float,
        travel: Float
    ) {
        if (!following) {
            this.from = from
            this.home = home
            this.toSmall = true
            this.travel = travel
            following = true
            active = true
            com.sonora.ui.components.PlayerMorph.flying = true
        }
        pull = p
    }

    /** The swipe let go far enough: the flight finishes from where the finger left it. */
    fun finish() {
        startAt = pull
        primed = false
        runs++
    }

    /** Where the cover lands. */
    fun target(
        small: androidx.compose.ui.geometry.Rect?,
        big: androidx.compose.ui.geometry.Rect?
    ): androidx.compose.ui.geometry.Rect? =
        if (toSmall) home ?: small ?: lastSmall else big

    /** Cancellation of an old runner must not hide a newer transition. */
    fun endRun(run: Int) {
        if (run == runs) end()
    }

    fun end() {
        // Held where it got to: dropping primed alone put the cover back at its start for
        // the one frame before it was taken away, a flash of the big cover after folding.
        startAt = progress
        active = false
        primed = false
        following = false
        pull = 0f
        from = null
        home = null
        com.sonora.ui.components.PlayerMorph.flying = false
    }
}

/** A recomposition scope of its own for [content], so what it reads rebuilds it alone. */
@Composable
internal fun FlightScope(content: @Composable () -> Unit) = content()

/** A tap on a line of text (the player's title and artists): it dims a little while pressed instead of drawing the grey ripple box, which sat over the... */
@Composable
private fun Modifier.quietTap(label: String, onClick: () -> Unit): Modifier {
    val source = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val dim by androidx.compose.animation.core.animateFloatAsState(if (pressed) 0.55f else 1f, tween(if (pressed) 60 else 220), label = "tapDim")
    return this
        .graphicsLayer { alpha = dim }
        .clickable(interactionSource = source, indication = null, onClickLabel = label, onClick = onClick)
}
