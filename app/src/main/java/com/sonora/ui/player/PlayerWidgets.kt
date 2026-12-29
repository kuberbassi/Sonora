package com.sonora.ui.player

import com.sonora.ui.theme.AppShapes

import com.sonora.ui.components.liquidDroplet
import com.sonora.ui.components.tipAnchor
import androidx.compose.foundation.focusable
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import com.sonora.data.settings.AppSettings
import com.sonora.ui.components.livingArt

import androidx.compose.runtime.withFrameNanos
import androidx.compose.runtime.produceState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import android.media.AudioManager
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.VisibilityThreshold
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import com.sonora.ui.theme.Icon
import androidx.compose.material3.IconButton
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import com.sonora.ui.theme.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.unit.Dp
import dev.chrisbanes.haze.hazeEffect
import dev.chrisbanes.haze.hazeSource
import androidx.compose.animation.animateColorAsState
import com.sonora.ui.theme.rememberArtworkSeed
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.Path
import androidx.compose.foundation.shape.RoundedCornerShape
import com.sonora.ui.components.glass
import androidx.compose.runtime.snapshotFlow
import com.sonora.ui.components.pressable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.blur
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.toArgb
import androidx.core.graphics.ColorUtils
import com.materialkolor.hct.Hct
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sonora.data.NerdStats
import com.sonora.data.model.ROW_ART_PX
import com.sonora.playback.AudioFormatInfo
import com.sonora.data.model.Song
import com.sonora.data.model.artworkAt
import com.sonora.data.settings.PlayerBackground
import com.sonora.ui.components.Artwork
import com.sonora.ui.formatTime
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.withLock
import coil3.request.allowHardware
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.theme.prismProgressLine

@Composable
fun MiniPlayer(
    song: Song,
    isPlaying: Boolean,
    isBuffering: Boolean,
    hasNext: Boolean,
    progress: () -> Float,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onPrevious: () -> Unit,
    onClick: () -> Unit,
    onDismiss: () -> Unit = {},
    /** A song to go back to: only then is the sideways swipe worth a tip, as both ways do something. */
    hasPrevious: Boolean = false,
    modifier: Modifier = Modifier,
    inline: Boolean = false,
    /** A still copy drawn inside the shrinking player card (see PlayerSheet): the same look, with no gestures, a solid face instead of glass, and not regi... */
    replica: Boolean = false,
    isLive: Boolean = false,
) {
    val offsetX = remember { Animatable(0f) }
    val offsetY = remember { Animatable(0f) }
    // Swipe-down positions and releases arrive here as commands, and this one writer executes them in order.
    val dragPositions = remember { kotlinx.coroutines.channels.Channel<MiniDragCommand>(kotlinx.coroutines.channels.Channel.CONFLATED) }
    LaunchedEffect(Unit) {
        // collectLatest by hand: each new command cancels the in-flight
        // animation and takes its place. (receiveAsFlow is not available
        // in this project's coroutines setup, so no Flow bridge.)
        var job: kotlinx.coroutines.Job? = null
        for (cmd in dragPositions) {
            job?.cancel()
            job = launch {
                when (cmd) {
                    is MiniDragCommand.Move -> offsetY.snapTo(cmd.y)
                    MiniDragCommand.SpringBack -> offsetY.animateTo(0f, spring(dampingRatio = 0.7f))
                    MiniDragCommand.Dismiss -> {
                        offsetY.animateTo(480f, tween(160))
                        onDismiss()
                    }
                }
            }
        }
    }
    // The chrome mirrors this so it can keep the card behind the dock while
    // it is pulled down; the sheet's replica never drags, and never writes.
    if (!replica) {
        LaunchedEffect(Unit) {
            snapshotFlow { offsetY.value }.collect { com.sonora.ui.components.PlayerMorph.miniDismiss = it }
        }
        // A song tapped in a list drops its disc in here once it's the one showing (Liquid song start).
        LaunchedEffect(song.videoId) { com.sonora.ui.components.LiquidStart.nowPlaying(song.videoId) }
    }
    val scope = rememberCoroutineScope()
    val threshold = with(LocalDensity.current) { 72.dp.toPx() }
    val dismissThreshold = with(LocalDensity.current) { 56.dp.toPx() }
    val matte = com.sonora.ui.theme.matteMetallicLook()
    val accent = if (matte) com.sonora.ui.theme.SonoraColors.InkDark else MaterialTheme.colorScheme.primary
    val track = if (matte) com.sonora.ui.theme.SonoraColors.InkDark.copy(alpha = 0.16f) else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.16f)
    val livePausedColor = if (matte) com.sonora.ui.theme.SonoraColors.InkMuted.copy(alpha = 0.45f) else MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.55f)
    val ringColor by animateColorAsState(
        when {
            isLive && isPlaying -> com.sonora.ui.theme.SonoraColors.StatusBroadcast
            isLive -> livePausedColor
            else -> accent
        },
        tween(220), label = "miniRingColor",
    )
    val ringTrack = if (isLive) ringColor.copy(alpha = 0.24f) else track
    val ringProgress: () -> Float = if (isLive) ({ 1f }) else progress
    // The cover's own colour, faded into the glass, so each song tints the card.
    val seed = rememberArtworkSeed(song.thumbnailUrl, keepLast = true)
    val colourFromCover = com.sonora.data.settings.AppSettings.ui.collectAsState().value.miniPlayerTint
    // The Material look's card is one solid tonal surface, like the bar it sits on.
    val expressive = com.sonora.ui.theme.expressiveLook()
    val tint by animateColorAsState(
        if (matte) com.sonora.ui.theme.SonoraColors.GlassMatte
        else if (expressive) MaterialTheme.colorScheme.surfaceContainerHigh
        else ((if (colourFromCover) seed else null) ?: MaterialTheme.colorScheme.surfaceContainerHigh).copy(alpha = 0.38f),
        tween(600), label = "miniTint",
    )

    val solid = MaterialTheme.colorScheme.surfaceContainerHigh
    val replicaFace = if (matte) com.sonora.ui.theme.SonoraColors.AluminumBase else androidx.compose.ui.graphics.lerp(solid, tint.copy(alpha = 1f), tint.alpha)
    val landing: Modifier = if (replica) Modifier else with(com.sonora.ui.components.PlayerMorph) { Modifier.miniLanding().hiddenWhilePulled() }
    if (inline) {
        Box(
            modifier
                .then(
                    if (replica) Modifier.background(replicaFace)
                    else with(com.sonora.ui.components.PlayerMorph) { Modifier.miniBarLanding(round = true).miniUnderCard() }
                        .glass(CircleShape, tint, swell = false, matteChrome = true)
                        .pullToOpen(round = true, onOpen = onClick)
                        .clickable(onClick = onClick),
                )
                .padding(4.dp),
            contentAlignment = Alignment.Center,
        ) {
            val inlineStroke = if (isLive) 4.dp else 3.dp
            val inlineSpinner = if (isLive) com.sonora.ui.theme.SonoraColors.AluminumLight.copy(alpha = 0.75f) else ringColor
            ProgressRing(ringProgress, ringColor, ringTrack, stroke = inlineStroke, modifier = Modifier.matchParentSize())
            Artwork(song.thumbnailUrl.artworkAt(ROW_ART_PX), Modifier.padding(4.dp).fillMaxSize().then(landing), CircleShape)
            if (isBuffering) CircularProgressIndicator(Modifier.matchParentSize(), strokeWidth = inlineStroke, color = inlineSpinner)
        }
        return
    }

    // One card in every page layout, like the one dock it sits on.
    val shape = AppShapes.large
    // Its swipes, pointed out once; not by the still copy inside the player card.
    val miniTip = com.sonora.ui.components.rememberTipTarget(
        com.sonora.data.tips.Tip.MINI_PLAYER,
        "Swipe right for the next song, left for the previous song, or down to stop the music.",
        enabled = !replica && hasNext && hasPrevious,
    )
    if (replica) {
        // No buttons that take a touch: the replica lies over the open player, at its full size and
        // invisible once the card is up, and its play and next buttons, centred on the screen,
        // used to swallow taps meant for the player under them (its "…" and heart among them).
        Box(modifier.background(replicaFace).clearAndSetSemantics { }) { MiniRow(song, isPlaying, isBuffering, hasNext, ringProgress, ringColor, ringTrack, isLive, null, null, landing) }
        return
    }
    Surface(
        onClick = onClick,
        shape = shape,
        color = Color.Transparent,
        contentColor = if (matte) com.sonora.ui.theme.SonoraColors.InkDark else androidx.compose.material3.LocalContentColor.current,
        modifier = modifier
            .then(with(com.sonora.ui.components.PlayerMorph) { Modifier.miniBarLanding(round = false).miniUnderCard() })
            .graphicsLayer {
                translationX = offsetX.value
                translationY = offsetY.value
                alpha = 1f - (offsetY.value / (dismissThreshold * 2.2f)).coerceIn(0f, 0.8f)
            }
            .glass(shape, tint, swell = false, matteChrome = true)
            .tipAnchor(miniTip)
            .pullToOpen(round = false, onOpen = onClick)
            .pointerInput(Unit) {
                detectHorizontalDragGestures(
                    onDragEnd = {
                        if (kotlin.math.abs(offsetX.value) > threshold) com.sonora.data.tips.Tips.done(com.sonora.data.tips.Tip.MINI_PLAYER)
                        when {
                            offsetX.value > threshold -> onNext()
                            offsetX.value < -threshold -> onPrevious()
                        }
                        scope.launch { offsetX.animateTo(0f, spring(dampingRatio = 0.7f)) }
                    },
                    onDragCancel = { scope.launch { offsetX.animateTo(0f) } },
                ) { change, amount ->
                    change.consume()
                    scope.launch { offsetX.snapTo(offsetX.value + amount * 0.6f) }
                }
            }
            .pointerInput(Unit) {
                // Swipe down to dismiss.
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    var decided = false
                    var engaged = false
                    var lastMoveY = 0f
                    var accX = 0f
                    var accY = 0f
                    while (true) {
                        val event = awaitPointerEvent()
                        val change = event.changes.firstOrNull { it.id == down.id } ?: break
                        if (!change.pressed) {
                            if (engaged) {
                                change.consume()
                                if (lastMoveY > dismissThreshold) {
                                    com.sonora.data.tips.Tips.done(com.sonora.data.tips.Tip.MINI_PLAYER)
                                    dragPositions.trySend(MiniDragCommand.Dismiss)
                                }
                                else dragPositions.trySend(MiniDragCommand.SpringBack)
                            }
                            break
                        }
                        // Accumulate the framework's own per-event deltas, exactly like the sideways detector.
                        val ddx = change.positionChange().x
                        val ddy = change.positionChange().y
                        accX += ddx
                        accY += ddy
                        if (!decided) {
                            when {
                                accY > viewConfiguration.touchSlop && accY > kotlin.math.abs(accX) * 1.2f -> {
                                    decided = true
                                    engaged = true
                                }
                                accY < -viewConfiguration.touchSlop || kotlin.math.abs(accX) > viewConfiguration.touchSlop -> decided = true
                            }
                        }
                        if (engaged) {
                            change.consume()
                            lastMoveY = (accY - viewConfiguration.touchSlop).coerceAtLeast(0f)
                            dragPositions.trySend(MiniDragCommand.Move(lastMoveY))
                        }
                    }
                }
            },
    ) {
        MiniRow(song, isPlaying, isBuffering, hasNext, ringProgress, ringColor, ringTrack, isLive, onTogglePlay, onNext, landing)
    }
}

/** The mini player's row: cover, title and artist, play in its progress ring, next. */
@Composable
private fun MiniRow(
    song: Song, isPlaying: Boolean, isBuffering: Boolean, hasNext: Boolean, progress: () -> Float,
    accent: Color, track: Color, isLive: Boolean, onTogglePlay: (() -> Unit)?, onNext: (() -> Unit)?, landing: Modifier,
) {
    val matte = com.sonora.ui.theme.matteMetallicLook()
    val stripModifier = if (matte && !isLive) {
        Modifier.prismProgressLine(progress)
    } else {
        Modifier
    }
    Row(
        Modifier.fillMaxSize().then(stripModifier).padding(start = 10.dp, end = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        AnimatedContent(
            song,
            transitionSpec = {
                (fadeIn(tween(com.sonora.ui.theme.MetalMotion.TRACK_SWAP_MS, easing = com.sonora.ui.theme.MetalMotion.Ease)) +
                    slideInVertically(tween(com.sonora.ui.theme.MetalMotion.TRACK_SWAP_MS, easing = com.sonora.ui.theme.MetalMotion.Ease)) { it / 4 }) togetherWith
                    fadeOut(tween(180, easing = com.sonora.ui.theme.MetalMotion.Ease))
            },
            label = "mini",
            modifier = Modifier.weight(1f),
        ) { s ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Artwork(s.thumbnailUrl.artworkAt(ROW_ART_PX), Modifier.size(44.dp).then(landing), AppShapes.small)
                Column(Modifier.padding(start = 12.dp)) {
                    Text(s.title, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold, color = if (matte) com.sonora.ui.theme.SonoraColors.InkDark else androidx.compose.material3.LocalContentColor.current)
                    com.sonora.ui.components.SubtitleLine(s.artist, explicit = s.isExplicit == true, style = MaterialTheme.typography.bodySmall, color = if (matte) com.sonora.ui.theme.SonoraColors.InkMuted else MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
        // Play inside the progress ring.
        val expressive = com.sonora.ui.theme.expressiveLook()
        val playPress = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
        Box(Modifier.size(if (expressive) 48.dp else 46.dp).clip(CircleShape).then(if (onTogglePlay != null) Modifier.clickable(interactionSource = playPress, indication = androidx.compose.material3.ripple(), onClick = onTogglePlay) else Modifier), contentAlignment = Alignment.Center) {
            val ringStroke = if (isLive) 3.5.dp else 2.5.dp
            val spinnerColor = if (isLive) com.sonora.ui.theme.SonoraColors.AluminumLight.copy(alpha = 0.75f) else accent
            ProgressRing(progress, accent, track, stroke = ringStroke, modifier = Modifier.matchParentSize().padding(3.dp))
            if (isBuffering) CircularProgressIndicator(Modifier.matchParentSize().padding(3.dp), strokeWidth = ringStroke, color = spinnerColor)
            if (expressive) {
                // The ring sits 3 dp in and is 2.5 dp wide, so its inside is 37 dp: a 31 dp button leaves 3 dp clear.
                val pressed by playPress.collectIsPressedAsState()
                val squash by androidx.compose.animation.core.animateFloatAsState(
                    if (pressed) 0.88f else 1f, spring(dampingRatio = 0.5f, stiffness = 600f), label = "miniPress",
                )
                Box(
                    Modifier.size(31.dp)
                        .graphicsLayer { scaleX = squash; scaleY = squash }
                        .background(MaterialTheme.colorScheme.primaryContainer, CircleShape),
                )
            }
            Icon(
                if (isPlaying) ImageVector.vectorResource(AppIcons.Pause) else ImageVector.vectorResource(AppIcons.PlayArrow),
                if (isPlaying) "Pause" else "Play",
                Modifier.size(if (expressive) 20.dp else 24.dp),
                tint = if (matte) com.sonora.ui.theme.SonoraColors.InkDark else if (expressive) MaterialTheme.colorScheme.onPrimaryContainer else androidx.compose.material3.LocalContentColor.current,
            )
        }
        MiniNext(onNext, hasNext) {
            Icon(ImageVector.vectorResource(AppIcons.SkipNext), "Next", Modifier.size(26.dp), tint = if (matte) com.sonora.ui.theme.SonoraColors.InkDark.copy(alpha = if (hasNext) 1f else 0.38f) else androidx.compose.material3.LocalContentColor.current)
        }
    }
}

/** The mini player's next button; without [onNext] (the sheet's replica) only its look, taking no touches. */
@Composable
private fun MiniNext(onNext: (() -> Unit)?, hasNext: Boolean, icon: @Composable () -> Unit) {
    if (onNext != null) IconButton(onClick = onNext, enabled = hasNext, content = icon)
    else Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
        androidx.compose.runtime.CompositionLocalProvider(
            androidx.compose.material3.LocalContentColor provides androidx.compose.material3.LocalContentColor.current.copy(alpha = if (hasNext) 1f else 0.38f),
            content = icon,
        )
    }
}

/** Swiping the mini player up opens the player, the cover growing out of it with the finger as it goes (see [com.sonora.ui.components.PlayerMorph.pull... */
@Composable
private fun Modifier.pullToOpen(round: Boolean, onOpen: () -> Unit): Modifier {
    val reduce = com.sonora.data.settings.AppSettings.ui.collectAsState().value.reduceAnimation
    val scope = rememberCoroutineScope()
    val back = remember { Animatable(0f) }
    val density = LocalDensity.current
    val screenH = with(density) { androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp.dp.toPx() }
    val openPx = with(density) { 90.dp.toPx() }
    val open by androidx.compose.runtime.rememberUpdatedState(onOpen)
    val morph = com.sonora.ui.components.PlayerMorph
    // Read and written on the gesture itself, never from a launched step: a
    // step landing after the finger lifts would pull the cover back up once
    // the player has started opening, and leave it hanging there.
    var pulled by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    fun settle(from: Float) = scope.launch {
        back.snapTo(from)
        back.animateTo(0f, spring(dampingRatio = 0.85f, stiffness = 500f)) { if (!reduce) morph.pullOpen(value, round, screenH) }
        morph.endPull()
    }
    // Taken away mid-pull (the player opened over it, the dock folded): let go of the cover.
    androidx.compose.runtime.DisposableEffect(Unit) { onDispose { morph.endPull() } }
    return pointerInput(round, reduce) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            pulled = 0f
            morph.pullFlingPx = 0f
            scope.launch { back.stop() }
            var lastT = down.uptimeMillis
            var velPx = 0f
            var engaged = false
            var released = false
            // A pull only once the finger has gone up past the touch slop, and more up than
            // sideways, as the swipe-down watcher below waits. Taking the first upward pixel
            // consumed the wobble every tap has, which cancelled the tap.
            var decided = false
            var upTravel = 0f
            var sideTravel = 0f
            try {
                while (true) {
                    val event = awaitPointerEvent()
                    val change = event.changes.firstOrNull { it.id == down.id } ?: break
                    if (!change.pressed) {
                        released = true
                        val far = pulled
                        pulled = 0f
                        if (engaged) change.consume()
                        if (far >= openPx || morph.pulling >= 0.25f) {
                            morph.pullFlingPx = velPx
                            open()
                        } else {
                            settle(far)
                        }
                        break
                    }
                    // The framework's own delta, never positions subtracted by hand: the bar itself moves with other drags (the dismiss below, the chrome scroll), and a...
                    val dy = change.positionChange().y
                    if (!decided) {
                        upTravel -= dy
                        sideTravel += change.positionChange().x
                        val slop = viewConfiguration.touchSlop
                        when {
                            upTravel > slop && upTravel > kotlin.math.abs(sideTravel) -> {
                                decided = true
                                // From where the finger came down, so the line to open is where it was.
                                pulled = upTravel
                                engaged = true
                                change.consume()
                                if (!reduce) morph.pullOpen(pulled, round, screenH)
                            }
                            upTravel < -slop || kotlin.math.abs(sideTravel) > slop -> decided = true
                        }
                    } else if (engaged) {
                        pulled = (pulled - dy).coerceAtLeast(0f)
                        if (pulled > 0f) {
                            change.consume()
                            if (!reduce) morph.pullOpen(pulled, round, screenH)
                            val dt = (change.uptimeMillis - lastT).toFloat()
                            if (dt > 0f) velPx = velPx * 0.6f + (-dy / dt * 1000f) * 0.4f
                        }
                    }
                    lastT = change.uptimeMillis
                }
            } finally {
                if (!released && pulled > 0f) {
                    val far = pulled
                    pulled = 0f
                    settle(far)
                }
            }
        }
    }
}

/** The mini player's cover steps aside while the flying copy of it is pulled up, and while a song's disc drops into its place. */
private fun Modifier.hiddenWhilePulled(): Modifier = graphicsLayer {
    // When the whole player is pulled up instead, the mini player keeps its cover under the card.
    alpha = if (com.sonora.ui.components.PlayerMorph.pulling > 0f && !com.sonora.ui.components.PlayerMorph.sheetMorph) 0f
    else com.sonora.ui.components.LiquidStart.miniCoverAlpha()
}

/** A circle that fills clockwise from the top as [progress] goes 0 to 1. */
@Composable
private fun ProgressRing(progress: () -> Float, color: Color, track: Color, stroke: Dp, modifier: Modifier = Modifier) {
    // Its own layer: the ring redraws as the song plays, the glass under it needn't.
    Canvas(modifier.graphicsLayer()) {
        val w = stroke.toPx()
        val inset = w / 2
        val arcSize = Size(size.width - w, size.height - w)
        drawArc(track, 0f, 360f, useCenter = false, topLeft = Offset(inset, inset), size = arcSize, style = Stroke(w))
        drawArc(color, -90f, 360f * progress().coerceIn(0f, 1f), useCenter = false, topLeft = Offset(inset, inset), size = arcSize, style = Stroke(w, cap = StrokeCap.Round))
    }
}

/** One line naming where the song is playing from, as a plain label, or "Now playing" when there isn't one. */
@Composable
fun SongStatus(source: String?) {
    Text(
        if (source.isNullOrBlank()) "Now playing" else com.sonora.i18n.Tr.f("Playing from {0}", source),
        style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        textAlign = TextAlign.Center,
    )
}

/** Codec, bitrate, sample rate and channels of what's actually playing. */
@Composable
fun NerdStatsLine(format: AudioFormatInfo?) {
    val picked by NerdStats.lastPicked.collectAsState()
    val startup by NerdStats.startupMs.collectAsState()
    val gain by NerdStats.loudnessGainDb.collectAsState()
    val engine by NerdStats.engine.collectAsState()
    val lossless by NerdStats.externalSource.collectAsState()
    val kbps = format?.bitrateKbps ?: picked?.second.takeIf { lossless == null }
    val parts = listOfNotNull(
        format?.codec,
        format?.bitDepth?.takeIf { it > 0 }?.let { "$it-bit" },
        kbps?.let { com.sonora.i18n.Tr.f("{0} kbps", it) },
        format?.sampleRateHz?.let { "%.1f kHz".format(it / 1000f) },
        format?.channels?.let { if (it == 2) "stereo" else if (it == 1) "mono" else com.sonora.i18n.Tr.f("{0} ch", it) },
        gain?.let { com.sonora.i18n.Tr.t("normalized %+.1f dB").format(it) },
        startup?.let { com.sonora.i18n.Tr.f("started in {0} ms", it) },
        (lossless ?: engine)?.let { com.sonora.i18n.Tr.f("via {0}", it) },
    )
    Text(
        parts.joinToString(" · ").ifEmpty { "Waiting for stream…" },
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
    )
}

/** Volume of the active output: the cast receiver when connected, otherwise the phone. */
@Composable
fun VolumeBar(modifier: Modifier = Modifier) {
    val session by com.sonora.cast.Cast.session.collectAsState()
    val receiver = session?.receiver
    // Cancel gestures and pending UI work when the output changes.
    androidx.compose.runtime.key(receiver) { OutputVolumeBar(receiver, modifier) }
}

@Composable
internal fun OutputVolumeBar(receiver: com.sonora.cast.Receiver?, modifier: Modifier) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val am = remember { context.getSystemService(AudioManager::class.java) }
    val max = remember { am?.getStreamMaxVolume(AudioManager.STREAM_MUSIC)?.coerceAtLeast(1) ?: 1 }
    val remoteVolume = receiver?.status?.collectAsState()?.value?.volume
    var volume by remember { mutableFloatStateOf(
        if (receiver != null) remoteVolume ?: 0f else (am?.getStreamVolume(AudioManager.STREAM_MUSIC) ?: 0).toFloat() / max
    ) }
    var dragging by remember { mutableStateOf(false) }
    var pending by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    val commands = remember { kotlinx.coroutines.sync.Mutex() }
    LaunchedEffect(remoteVolume, dragging, pending) {
        if (receiver != null && !dragging && pending == 0) remoteVolume?.let { volume = it.coerceIn(0f, 1f) }
    }
    LaunchedEffect(am) {
        if (receiver != null) return@LaunchedEffect
        while (true) {
            // Off screen the slider can't be seen: it's read again when the app comes back.
            com.sonora.playback.AppOnScreen.awaitShown()
            if (!dragging) volume = (am?.getStreamVolume(AudioManager.STREAM_MUSIC) ?: 0).toFloat() / max
            delay(400)
        }
    }
    fun commit() {
        val level = volume
        if (receiver == null) {
            am?.setStreamVolume(AudioManager.STREAM_MUSIC, (level * max).roundToInt(), 0)
        } else {
            pending++
            scope.launch {
                try {
                    commands.withLock { receiver.setVolume(level) }
                } catch (cancelled: kotlinx.coroutines.CancellationException) {
                    throw cancelled
                } catch (_: Exception) {
                    com.sonora.data.Pills.info(com.sonora.i18n.Tr.f("Couldn't change the volume on {0}", receiver.name), context)
                } finally {
                    pending--
                }
            }
        }
    }
    fun adjust(step: Float) {
        volume = (volume + step).coerceIn(0f, 1f)
        commit()
    }
    var focused by remember { mutableStateOf(false) }
    val focusInk = MaterialTheme.colorScheme.primary
    val step = if (receiver != null) 0.05f else 1f / max
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Icon(ImageVector.vectorResource(AppIcons.VolumeDown), "Volume down", tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(40.dp).clip(CircleShape).clickable { adjust(-step) }.padding(10.dp))
        val track = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.18f)
        val fill = MaterialTheme.colorScheme.onSurface
        fun preview(x: Float, width: Int) {
            if (width <= 0) return
            volume = (x / width).coerceIn(0f, 1f)
            if (receiver == null) commit()
        }
        Canvas(
            Modifier
                .weight(1f)
                .height(28.dp)
                .onFocusChanged { focused = it.isFocused }
                .onKeyEvent { e ->
                    when (e.key) {
                        Key.DirectionLeft, Key.DirectionRight -> {
                            if (e.type == KeyEventType.KeyDown) adjust(if (e.key == Key.DirectionRight) step else -step)
                            true
                        }
                        else -> false
                    }
                }
                .focusable()
                .semantics {
                    contentDescription = receiver?.let { com.sonora.i18n.Tr.f("{0} volume", it.name) } ?: com.sonora.i18n.Tr.t("Media volume")
                    progressBarRangeInfo = ProgressBarRangeInfo(volume, 0f..1f)
                    setProgress { volume = it.coerceIn(0f, 1f); commit(); true }
                }
                .pointerInput(max, receiver) { detectTapGestures { preview(it.x, size.width); commit() } }
                .pointerInput(max, receiver) {
                    detectSidewaysDrag(
                        onDragStart = { dragging = true },
                        onDragEnd = { commit(); dragging = false },
                        onDragCancel = { dragging = false },
                    ) { change, _ ->
                        change.consume()
                        preview(change.position.x, size.width)
                    }
                },
        ) {
            val h = (if (focused) 8.dp else 4.dp).toPx()
            val y = (size.height - h) / 2
            val f = volume.coerceIn(0f, 1f)
            drawRoundRect(track, Offset(0f, y), Size(size.width, h), CornerRadius(h / 2))
            if (focused) drawRoundRect(focusInk, Offset(0f, y - 3.dp.toPx()), Size(size.width, h + 6.dp.toPx()), CornerRadius(h), style = Stroke(2.dp.toPx()))
            drawRoundRect(fill, Offset(0f, y), Size(size.width * f, h), CornerRadius(h / 2))
        }
        Icon(ImageVector.vectorResource(AppIcons.VolumeUp), "Volume up", tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(40.dp).clip(CircleShape).clickable { adjust(step) }.padding(10.dp))
    }
}

/** An empty area that still skips tracks on a sideways swipe, for full-screen cover mode. */
@Composable
fun ArtworkSwipeArea(
    onSwipeNext: () -> Unit,
    onSwipePrevious: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable androidx.compose.foundation.layout.BoxScope.() -> Unit = {},
) {
    val threshold = with(LocalDensity.current) { 96.dp.toPx() }
    var dx by remember { mutableFloatStateOf(0f) }
    Box(
        if (!enabled) modifier else modifier.pointerInput(Unit) {
            detectSidewaysDrag(
                onDragStart = { dx = 0f },
                onDragEnd = {
                    when {
                        dx < -threshold -> onSwipeNext()
                        dx > threshold -> onSwipePrevious()
                    }
                },
            ) { change, amount ->
                change.consume()
                dx += amount
            }
        },
        content = content,
    )
}

/** The cover as a record: round, with grooves and a spindle hole, turning gently once every 20 seconds while playing, resting where it stopped on pause. */
@Composable
fun VinylPane(
    song: Song,
    isPlaying: Boolean,
    onSwipeNext: () -> Unit,
    onSwipePrevious: () -> Unit,
    animate: Boolean,
    modifier: Modifier = Modifier,
    /** The song's music video is showing in the record's place. */
    musicVideo: Boolean = false,
    /** The playback player's video picture, drawn while [musicVideo]. */
    videoSurface: @Composable androidx.compose.foundation.layout.BoxScope.() -> Unit = {},
) {
    var angle by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(isPlaying, animate) {
        if (!isPlaying || !animate) return@LaunchedEffect
        var last = 0L
        while (true) {
            androidx.compose.runtime.withFrameNanos { now ->
                if (last != 0L) angle = (angle + (now - last) / 1_000_000_000f * VINYL_DEGREES_PER_SECOND) % 360f
                last = now
            }
        }
    }
    val groove = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.07f)
    ArtworkSwipeArea(onSwipeNext = onSwipeNext, onSwipePrevious = onSwipePrevious, modifier = modifier.fillMaxWidth()) {
        if (musicVideo) {
            // The record rests and the video takes its place, unturned: a turning
            // picture would fight the frame's own fitting.
            Box(
                Modifier
                    .fillMaxWidth(0.92f)
                    .aspectRatio(16f / 9f)
                    .align(Alignment.Center)
                    .clip(AppShapes.large)
            ) { videoSurface() }
        } else Box(
            Modifier
                .fillMaxWidth(0.92f)
                .aspectRatio(1f)
                .align(Alignment.Center)
                .graphicsLayer {
                    rotationZ = angle
                    shadowElevation = 30.dp.toPx()
                    shape = CircleShape
                    clip = true
                }
                .background(com.sonora.ui.theme.SonoraColors.VinylBlack),
            contentAlignment = Alignment.Center,
        ) {
            Artwork(
                song.thumbnailUrl.artworkAt(com.sonora.data.model.PLAYER_ART_PX),
                Modifier.fillMaxSize(0.62f).clip(CircleShape),
                CircleShape,
            )
            androidx.compose.foundation.Canvas(Modifier.fillMaxSize()) {
                val r = size.minDimension / 2
                // Grooves between the label and the rim.
                var ring = r * 0.66f
                while (ring < r * 0.98f) {
                    drawCircle(groove, radius = ring, style = androidx.compose.ui.graphics.drawscope.Stroke(width = 1.2f))
                    ring += r * 0.035f
                }
                drawCircle(com.sonora.ui.theme.SonoraColors.VinylBlack, radius = r * 0.045f)
                drawCircle(Color.White.copy(alpha = 0.25f), radius = r * 0.045f, style = androidx.compose.ui.graphics.drawscope.Stroke(width = 1.5f))
            }
        }
    }
}

private const val VINYL_DEGREES_PER_SECOND = 360f / 20f

/** While the seek bar is dragged, the line sung at that point in a bubble above the finger. */
@Composable
internal fun BoxScope.ScrubLyric(dragFraction: Float?, durationMs: Long, lyricAt: (Long) -> String?) {
    var last by remember { mutableStateOf<String?>(null) }
    var lastFraction by remember { mutableStateOf(0f) }
    val line = dragFraction?.let { lyricAt((it * durationMs).toLong()) }
    if (dragFraction != null) {
        lastFraction = dragFraction
        if (line != null) last = line
    }
    val shown by animateFloatAsState(if (dragFraction != null && last != null) 1f else 0f, spring(dampingRatio = 0.8f, stiffness = 500f), label = "scrubLyric")
    if (shown <= 0.01f || last == null) return
    val text = last!!
    Box(
        Modifier
            .layout { measurable, constraints ->
                val maxW = (constraints.maxWidth * 0.8f).toInt()
                val p = measurable.measure(androidx.compose.ui.unit.Constraints(maxWidth = maxW))
                layout(constraints.maxWidth, 0) {
                    val center = (constraints.maxWidth * lastFraction).toInt()
                    val x = (center - p.width / 2).coerceIn(0, (constraints.maxWidth - p.width).coerceAtLeast(0))
                    p.place(x, -p.height - 6.dp.roundToPx())
                }
            }
            .graphicsLayer {
                alpha = shown
                val s = 0.85f + 0.15f * shown
                scaleX = s
                scaleY = s
                transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0.5f, 1f)
                translationY = (1f - shown) * 8.dp.toPx()
            }
            .clip(AppShapes.medium)
            .background(MaterialTheme.colorScheme.surfaceContainerHighest.copy(alpha = 0.92f))
            .padding(horizontal = 14.dp, vertical = 8.dp),
    ) {
        androidx.compose.animation.AnimatedContent(
            text,
            transitionSpec = { (fadeIn(tween(160)) + slideInVertically(tween(200)) { it / 3 }) togetherWith fadeOut(tween(120)) },
            label = "scrubLine",
        ) { t ->
            Text(t, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        }
    }
}

/** How far left or right on a remote moves the song: 10 seconds, or a fiftieth of a long one. */
internal fun seekStepMs(key: Key, durationMs: Long): Long? {
    if (durationMs <= 0) return null
    val step = maxOf(10_000L, durationMs / 50)
    return when (key) {
        Key.DirectionRight, Key.MediaFastForward -> step
        Key.DirectionLeft, Key.MediaRewind -> -step
        else -> null
    }
}

/** How long a let-go seek is held on the bar at most, waiting for the player to get there. */
internal const val SEEK_HOLD_MS = 2_000L
/** Close enough to the let-go point to count as there. */
internal const val SEEK_LANDED_MS = 700L

// The flowing seek-bar waves' helpers, ported from LastWave's WavySeekBar.kt.

internal fun Color.shiftTonal(lightnessDelta: Float, saturationScale: Float): Color {
    val hsv = FloatArray(3)
    android.graphics.Color.RGBToHSV(
        (red * 255).toInt().coerceIn(0, 255),
        (green * 255).toInt().coerceIn(0, 255),
        (blue * 255).toInt().coerceIn(0, 255),
        hsv,
    )
    val originalSaturation = hsv[1]
    hsv[1] = (hsv[1] * saturationScale).coerceIn(if (originalSaturation > 0.05f) 0.15f else 0f, 1f)
    hsv[2] = (hsv[2] + lightnessDelta).coerceIn(0.25f, 1f)
    return Color(android.graphics.Color.HSVToColor(hsv))
}

/** Ensures a color has sufficient perceived luminance and saturation to stand out vibrantly on dark scrims and backgrounds without washing out or disa... */
internal fun Color.ensureLuminousForDarkBackground(minLuminance: Float = 0.38f): Color {
    val argb = this.toArgb()
    val currentLuminance = ColorUtils.calculateLuminance(argb).toFloat()
    if (currentLuminance >= minLuminance) {
        return this
    }

    val hsl = FloatArray(3)
    ColorUtils.colorToHSL(argb, hsl)

    // If nearly achromatic (dark gray/black cover art), bring to a clean, crisp off-white/silver
    if (hsl[1] < 0.12f) {
        hsl[2] = hsl[2].coerceAtLeast(0.82f)
        return Color(ColorUtils.HSLToColor(hsl))
    }

    // Elevate lightness iteratively until target relative luminance is met
    var step = 0
    while (step < 20) {
        hsl[2] = (hsl[2] + 0.04f).coerceAtMost(0.92f)
        // Prevent high-saturation low-luminance hues (like deep blue) from staying too dark
        if (hsl[1] > 0.85f && hsl[2] < 0.65f) {
            hsl[1] = (hsl[1] * 0.96f).coerceAtLeast(0.60f)
        }
        val candidate = ColorUtils.HSLToColor(hsl)
        if (ColorUtils.calculateLuminance(candidate).toFloat() >= minLuminance) {
            return Color(candidate)
        }
        step++
    }

    return Color(ColorUtils.HSLToColor(hsl))
}

internal fun wavePhase(seconds: Float, periodSeconds: Float): Float {
    val cycles = seconds / periodSeconds
    return (cycles - kotlin.math.floor(cycles)) * (2 * PI).toFloat()
}
