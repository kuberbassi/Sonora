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

/** A slim seek bar that thickens while dragged. */
@Composable
fun SeekBar(
    position: () -> Long,
    buffered: () -> Long,
    durationMs: Long,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
    wavy: Boolean = false,
    playing: Boolean = false,
    /** The lyric line sung at a moment, shown above the finger while the bar is dragged. */
    lyricAt: ((Long) -> String?)? = null,
    /** Where the song's parts (verse, chorus) begin, in ms, marked as small gaps in the track. */
    marks: List<Long> = emptyList(),
    /** Flowing waves on the track itself, moving with the beat. Only ever passed for the plain bar. */
    visualizer: Boolean = false,
    quality: (@Composable () -> Unit)? = null,
    /** The elapsed/total row under the track (and the quality slot it hosts); off where the caller draws its own times. */
    showTimes: Boolean = true,
    /** Called with true while the bar is being scrubbed, false when the finger lifts. */
    onScrubbing: ((Boolean) -> Unit)? = null,
    /** Pins the bar at 100% and disables seeking for YouTube live stations. */
    liveLocked: Boolean = false,
) {
    var dragFraction by remember(durationMs) { mutableStateOf<Float?>(null) }
    // Where the finger let go (or tapped), held until the player has got there: the seek takes
    // a few frames, and drawn from the player's position at once the line went back to where
    // it was and then jumped to the new place.
    var heldFraction by remember(durationMs) { mutableStateOf<Float?>(null) }
    LaunchedEffect(heldFraction, durationMs) {
        val held = heldFraction ?: return@LaunchedEffect
        if (durationMs <= 0) { heldFraction = null; return@LaunchedEffect }
        val target = (held * durationMs).toLong()
        kotlinx.coroutines.withTimeoutOrNull(SEEK_HOLD_MS) {
            while (kotlin.math.abs(position() - target) > SEEK_LANDED_MS) androidx.compose.runtime.withFrameNanos { }
        }
        heldFraction = null
    }
    // A caller that auto-hides its chrome needs to know a scrub is in flight.
    LaunchedEffect(dragFraction != null) { onScrubbing?.invoke(dragFraction != null) }
    fun seekTo(f: Float) {
        if (liveLocked || durationMs <= 0) return
        heldFraction = f.coerceIn(0f, 1f)
        onSeek((f.coerceIn(0f, 1f) * durationMs).toLong())
    }
    var scrubStartY by remember { mutableStateOf(0f) }
    var fineScrubbing by remember { mutableStateOf(false) }
    // The wave travels while music plays and flattens out when it stops.
    // Only animated while it can be seen, so an idle bar costs no frames.
    val phaseState = if (wavy && playing) rememberWavePhase() else null
    val amplitude by animateFloatAsState(if (wavy && playing && dragFraction == null) 1f else 0f, tween(400), label = "amp")
    val look = AppSettings.ui.collectAsState().value
    val base = look.seekbarThickness.dp.dp
    val trackHeight by animateDpAsState(if (dragFraction != null) base * 2 else base, label = "track")
    // The dot rides the track; the line stands across it; "While dragging" only shows while held.
    val thumbShown = !liveLocked && when (look.seekbarThumb) {
        com.sonora.data.settings.SeekbarThumb.DOT, com.sonora.data.settings.SeekbarThumb.LINE -> dragFraction == null
        com.sonora.data.settings.SeekbarThumb.TOUCH -> dragFraction != null
        com.sonora.data.settings.SeekbarThumb.NONE -> false
    }
    val thumbRadius by animateDpAsState(if (thumbShown) maxOf(7.dp, base * 0.9f + 3.dp) else 0.dp, label = "thumb")
    val lineThumb = look.seekbarThumb == com.sonora.data.settings.SeekbarThumb.LINE
    val active = when (look.seekbarColor) {
        com.sonora.data.settings.SeekbarColor.PLAIN -> MaterialTheme.colorScheme.onSurface
        else -> MaterialTheme.colorScheme.primary
    }
    val gradientEnd = MaterialTheme.colorScheme.tertiary
    val matte = com.sonora.ui.theme.matteMetallicLook()
    val gradient = look.seekbarColor == com.sonora.data.settings.SeekbarColor.GRADIENT
    val gradientColors = if (matte) com.sonora.ui.theme.MattePrismColors else listOf(active, gradientEnd)
    val shownMarks = if (look.seekbarMarks) marks else emptyList()
    val inactive = if (matte) com.sonora.ui.theme.SonoraColors.AluminumBase.copy(alpha = 0.14f) else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.18f)
    val bufferedColor = if (matte) com.sonora.ui.theme.SonoraColors.AluminumBase.copy(alpha = 0.26f) else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.3f)
    val markDot = if (matte) com.sonora.ui.theme.SonoraColors.AluminumLight.copy(alpha = 0.68f) else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.6f)

    val seekHaptics = com.sonora.ui.components.rememberHaptics()
    fun fraction(): Float = if (liveLocked) 1f else dragFraction ?: heldFraction
    ?: if (durationMs > 0) (position().toFloat() / durationMs).coerceIn(0f, 1f) else 0f
    // Until the song's length is known there's nothing to seek: a band of light runs along the
    // track instead, so it reads as loading rather than stuck at the start.
    val loading = !liveLocked && durationMs <= 0
    val sweep = if (loading && playing && !look.reduceAnimation) rememberInfiniteTransition(label = "seekLoading")
        .animateFloat(-0.3f, 1.3f, infiniteRepeatable(tween(1_300, easing = LinearEasing)), label = "sweep") else null
    val sheen = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.55f)

    // The wave's path, made again in place each frame rather than a new one every frame.
    val wavePath = remember { Path() }
    // The flowing waves over the played part, ported from LastWave's wavy progress track (WavySeekBar.kt): three rolling gradient waves. Their clock runs...
    val waveClock = remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    // How hard the music is hitting right now, smoothed from the same levels the cover glow breathes with: it drives the waves' flow and height, so they...
    val waveLow = remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    val waveMid = remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    val waveHigh = remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    androidx.compose.runtime.DisposableEffect(visualizer) {
        if (visualizer) com.sonora.playback.AudioLevels.hold()
        onDispose { if (visualizer) com.sonora.playback.AudioLevels.release() }
    }
    val wavesActive = visualizer && playing && dragFraction == null
    LaunchedEffect(wavesActive) {
        if (!wavesActive) return@LaunchedEffect
        var paceS = 0f
        // Each layer's dance, with its spring velocity, stepped HERE - once per drawn frame, with the frame's own dt.
        val lowXV = floatArrayOf(0f, 0f)
        val midXV = floatArrayOf(0f, 0f)
        val highXV = floatArrayOf(0f, 0f)
        var seeded = false
        var last = 0L
        while (true) {
            // An endless animation, so tests waiting for the screen to settle don't wait forever.
            androidx.compose.animation.core.withInfiniteAnimationFrameNanos { now ->
                val lvl = com.sonora.playback.AudioLevels.atSmooth(position())
                // The flow's speed follows the song's pace (how busy its hits are, averaged over seconds in the levels): a calm song drifts, a fast one rolls, and th...
                val dtF = if (last != 0L) ((now - last) / 1_000_000_000f).coerceIn(0f, 0.1f) else 0f
                paceS += ((lvl?.pace ?: 0f) - paceS) * (1f - kotlin.math.exp(-dtF / 0.4f))
                // One critically damped spring step, closed form like the levels' own.
                fun step(xv: FloatArray, goal: Float) {
                    val omega = 10f + 12f * ((goal - xv[0]) / 0.12f).coerceIn(0f, 1f)
                    val a = xv[0] - goal
                    val b = xv[1] + omega * a
                    val e = kotlin.math.exp(-omega * dtF)
                    xv[0] = goal + (a + b * dtF) * e
                    xv[1] = (b - omega * (a + b * dtF)) * e
                }
                if (!seeded) {
                    lowXV[0] = lvl?.tLow ?: 0f
                    midXV[0] = lvl?.tMid ?: 0f
                    highXV[0] = lvl?.tHigh ?: 0f
                    seeded = true
                } else if (dtF > 0f) {
                    step(lowXV, lvl?.tLow ?: 0f)
                    step(midXV, lvl?.tMid ?: 0f)
                    step(highXV, lvl?.tHigh ?: 0f)
                }
                waveLow.floatValue = lowXV[0].coerceIn(0f, 1f)
                waveMid.floatValue = midXV[0].coerceIn(0f, 1f)
                waveHigh.floatValue = highXV[0].coerceIn(0f, 1f)
                if (last != 0L) {
                    val dt = (now - last) / 1_000_000_000f
                    waveClock.floatValue = (waveClock.floatValue + dt * (0.3f + paceS * 1.3f)) % 93.6f
                }
                last = now
            }
        }
    }
    val waveAmp1 by animateFloatAsState(if (dragFraction != null) 1.2f else 13f, tween(180), label = "waveAmp1")
    val waveAmp2 by animateFloatAsState(if (dragFraction != null) 1.2f else 10f, tween(180), label = "waveAmp2")
    val waveAmp3 by animateFloatAsState(if (dragFraction != null) 1.2f else 7.5f, tween(180), label = "waveAmp3")
    val wavePrimary = remember(active) { active.ensureLuminousForDarkBackground(0.38f) }
    val waveSecondaryBase = MaterialTheme.colorScheme.secondary
    val waveSecondary = remember(waveSecondaryBase) { waveSecondaryBase.ensureLuminousForDarkBackground(0.32f) }
    val waveTertiary = remember(gradientEnd) { gradientEnd.ensureLuminousForDarkBackground(0.28f) }
    val waveLayer1 = remember(waveTertiary) {
        listOf(
            waveTertiary.shiftTonal(+0.18f, 0.85f).copy(alpha = 0.40f),
            waveTertiary.shiftTonal(-0.06f, 1.15f).copy(alpha = 0.30f),
        )
    }
    val waveLayer2 = remember(waveSecondary) {
        listOf(
            waveSecondary.shiftTonal(-0.08f, 1.15f).copy(alpha = 0.68f),
            waveSecondary.shiftTonal(+0.18f, 0.85f).copy(alpha = 0.58f),
        )
    }
    val waveBaseline = remember(wavePrimary) { listOf(wavePrimary.shiftTonal(+0.20f, 0.90f), wavePrimary.shiftTonal(-0.05f, 1.15f)) }
    val waveLayer3 = remember(waveBaseline) {
        listOf(
            waveBaseline[0].copy(alpha = 0.95f),
            waveBaseline[1].copy(alpha = 0.88f),
        )
    }
    // The same layers dimmed, for the waves' stretch over the unplayed part.
    val waveDim1 = remember(waveLayer1) { waveLayer1.map { it.copy(alpha = it.alpha * 0.38f) } }
    val waveDim2 = remember(waveLayer2) { waveLayer2.map { it.copy(alpha = it.alpha * 0.38f) } }
    val waveDim3 = remember(waveLayer3) { waveLayer3.map { it.copy(alpha = it.alpha * 0.38f) } }
    // The flowing lines' paths, remade in place each frame like the wavy bar's.
    val flowPathA = remember { Path() }
    val flowPathB = remember { Path() }
    val flowPathC = remember { Path() }
    // A remote or keyboard focuses the bar and moves through the song with left and right.
    var focused by remember { mutableStateOf(false) }
    val focusRing = MaterialTheme.colorScheme.primary

    Column(modifier) {
        Box {
            if (lyricAt != null) ScrubLyric(dragFraction, durationMs, lyricAt)
            Canvas(
                Modifier
                    .fillMaxWidth()
                    // Reserve the actual touch target in layout; thick tracks and
                    // their handles must not spill into the quality button below.
                    .height(maxOf(48.dp, base * 6f))
                    .onFocusChanged { focused = it.isFocused }
                    .onKeyEvent { e ->
                        if (liveLocked) return@onKeyEvent false
                        val step = seekStepMs(e.key, durationMs) ?: return@onKeyEvent false
                        if (e.type == KeyEventType.KeyDown) onSeek((position() + step).coerceIn(0L, durationMs))
                        true
                    }
                    .focusable()
                    // Redrawn every frame while playing; its own layer keeps that from
                    // re-recording the rest of the player.
                    .graphicsLayer()
                    .semantics {
                        contentDescription = if (liveLocked) {
                            "Live station, pinned to live edge."
                        } else {
                            "Playback position. Drag away from the bar for fine scrubbing."
                        }
                        progressBarRangeInfo = ProgressBarRangeInfo(fraction(), 0f..1f)
                        setProgress { value ->
                            if (liveLocked || durationMs <= 0) false else {
                                onSeek((value.coerceIn(0f, 1f) * durationMs).toLong()); true
                            }
                        }
                    }
                    .pointerInput(durationMs, liveLocked) {
                        if (liveLocked) return@pointerInput
                        detectTapGestures { offset ->
                            seekTo(offset.x / size.width)
                        }
                    }
                    .pointerInput(durationMs, liveLocked) {
                        if (liveLocked) return@pointerInput
                        detectSidewaysDrag(
                            onDragStart = { scrubStartY = it.y; dragFraction = (it.x / size.width).coerceIn(0f, 1f) },
                            onDragEnd = {
                                dragFraction?.let { seekTo(it) }
                                dragFraction = null
                                fineScrubbing = false
                            },
                            onDragCancel = { dragFraction = null; fineScrubbing = false },
                        ) { change, delta ->
                            change.consume()
                            fineScrubbing = kotlin.math.abs(change.position.y - scrubStartY) > 48.dp.toPx()
                            val speed = if (fineScrubbing) 0.2f else 1f
                            val f = ((dragFraction ?: 0f) + delta / size.width * speed).coerceIn(0f, 1f)
                            // A soft tick each time the drag crosses a tenth of the song, and a firmer one at either end.
                            val before = dragFraction
                            if (before != null && (before * 10).toInt() != (f * 10).toInt()) seekHaptics.tick()
                            if (before != null && before > 0f && before < 1f && (f == 0f || f == 1f)) seekHaptics.press()
                            dragFraction = f
                        }
                    },
            ) {
                val h = trackHeight.toPx() * (if (focused) 2f else 1f)
                val y = (size.height - h) / 2
                val r = CornerRadius(h / 2)
                val f = fraction()
                if (focused) drawRoundRect(focusRing, Offset(-3.dp.toPx(), y - 3.dp.toPx()), Size(size.width + 6.dp.toPx(), h + 6.dp.toPx()), CornerRadius(h / 2 + 3.dp.toPx()), style = Stroke(2.dp.toPx()))
                // The three rolling waves, drawn FIRST so the bar drawn over them covers their feet, and spanning the bar's WHOLE width: bright over the played part...
                if (visualizer && amplitude == 0f) {
                    val span = size.width
                    val thumbX = (f * span).coerceIn(0f, span)
                    val mid = size.height / 2
                    val topY = mid - h / 2
                    // One envelope only, and a short one, so the waves rise early (no dead stretch at the left) and land close to the far tip.
                    val transition = minOf(44.dp.toPx(), span * 0.5f)
                    val invTransition = if (transition > 0f) 1f / transition else 0f
                    val step = 1.5.dp.toPx()
                    fun smootherstep(t: Float): Float {
                        val c = t.coerceIn(0f, 1f)
                        return c * c * c * (c * (c * 6f - 15f) + 10f)
                    }
                    fun wave(path: Path, wavelengthDp: Float, amplitudeDp: Float, phase: Float, edge: Float, level: Float) {
                        val amp = amplitudeDp.dp.toPx() * (0.32f + level * 0.95f)
                        val k = (2 * PI / wavelengthDp.dp.toPx()).toFloat()
                        // The line's baseline IS the bar's own outline: it starts at the bar's tip centre, hugs the rounded corner up to the top edge, runs along it, and div...
                        val r = h / 2
                        fun baseY(x: Float): Float {
                            val d = minOf(x, span - x)
                            return if (d >= r) topY else mid - kotlin.math.sqrt(r * r - (r - d) * (r - d))
                        }
                        path.reset()
                        path.moveTo(0f, mid)
                        var x = 0f
                        while (x < span) {
                            val envelope = if (invTransition > 0f) {
                                smootherstep(x * invTransition * edge) * smootherstep((span - x) * invTransition * edge)
                            } else {
                                1f
                            }
                            path.lineTo(x, baseY(x) - (0.5f + 0.5f * sin(x * k - phase)) * amp * envelope)
                            x += step
                        }
                        path.lineTo(span, mid)
                        // Close the shape along the bar's own outline, walking back underneath the curve, so the layer is a solid wave standing on the bar - filled, not a ho...
                        var bx = span - step
                        while (bx > 0f) {
                            path.lineTo(bx, baseY(bx))
                            bx -= step
                        }
                        path.lineTo(0f, mid)
                        path.close()
                    }
                    val t = waveClock.floatValue
                    wave(flowPathA, 160f, waveAmp1, wavePhase(t, 2.4f) + 2.2f, 1.8f, waveLow.floatValue)
                    wave(flowPathB, 125f, waveAmp2, wavePhase(t, 1.8f) + 1.2f, 1.8f, waveMid.floatValue)
                    wave(flowPathC, 95f, waveAmp3, wavePhase(t, 1.3f), 1f, waveHigh.floatValue)
                    // A layer's brush over one stretch of the bar, dissolving at the bar's tips (fadeIn/fadeOut) so no hard edge ever shows.
                    fun layerBrush(colors: List<Color>, from: Float, to: Float, fadeIn: Boolean, fadeOut: Boolean, fadeOutWidth: Float = 40.dp.toPx()): Brush {
                        val width = (to - from).coerceAtLeast(1f)
                        val fade = 40.dp.toPx()
                        val inStop = if (fadeIn) (fade / width).coerceIn(0f, 1f) else 0f
                        val outStop = if (fadeOut) (1f - fadeOutWidth / width).coerceIn(0f, 1f) else 1f
                        return Brush.horizontalGradient(
                            0f to colors[0].copy(alpha = if (fadeIn) 0f else colors[0].alpha),
                            inStop to colors[0],
                            outStop to colors[1],
                            1f to colors[1].copy(alpha = if (fadeOut) 0f else colors[1].alpha),
                            startX = from, endX = to,
                        )
                    }
                    // One brush for the layer's whole width: its colours run uninterrupted from tip to tip, and only the ALPHA melts - bright on the played side, easing...
                    fun junctionBrush(colors: List<Color>, dimmed: List<Color>): Brush {
                        val melt = 56.dp.toPx()
                        val tip = 40.dp.toPx()
                        // The tip fades give way when the thumb comes near them: the fade-in must finish before the melt starts, and the fade-out must not begin before the m...
                        val m0 = maxOf(0f, thumbX - melt / 2)
                        val m1 = minOf(span, thumbX + melt / 2)
                        val fadeInEnd = minOf(tip, m0)
                        val fadeOutStart = maxOf(span - tip, m1)
                        val stops = mutableListOf<Pair<Float, Color>>()
                        var last = 0f
                        fun stop(atPx: Float, color: Color) {
                            val v = maxOf((atPx / span).coerceIn(0f, 1f), last)
                            stops += v to color
                            last = v
                        }
                        stop(0f, colors[0].copy(alpha = 0f))
                        stop(fadeInEnd, colors[0])
                        stop(m0, androidx.compose.ui.graphics.lerp(colors[0], colors[1], (m0 / span).coerceIn(0f, 1f)))
                        stop(m1, androidx.compose.ui.graphics.lerp(dimmed[0], dimmed[1], (m1 / span).coerceIn(0f, 1f)))
                        stop(fadeOutStart, dimmed[1])
                        stop(span, dimmed[1].copy(alpha = 0f))
                        return Brush.horizontalGradient(*stops.toTypedArray(), startX = 0f, endX = span)
                    }
                    fun drawLayer(path: Path, colors: List<Color>, dimmed: List<Color>) {
                        when {
                            thumbX <= 0f -> drawPath(path, layerBrush(dimmed, 0f, span, fadeIn = true, fadeOut = true))
                            thumbX >= span -> drawPath(path, layerBrush(colors, 0f, span, fadeIn = true, fadeOut = true))
                            else -> drawPath(path, junctionBrush(colors, dimmed))
                        }
                    }
                    drawLayer(flowPathA, waveLayer1, waveDim1)
                    drawLayer(flowPathB, waveLayer2, waveDim2)
                    drawLayer(flowPathC, waveLayer3, waveDim3)
                }
                val b = if (durationMs > 0) (buffered().toFloat() / durationMs).coerceIn(0f, 1f) else 0f
                // Under the wave, the straight track starts where the played part ends: drawn the
                // whole way along, it showed as a flat line behind the wave.
                val trackFrom = if (amplitude > 0f && sweep == null) (size.width * f + h * 0.5f * amplitude).coerceAtMost(size.width) else 0f
                if (trackFrom < size.width) drawRoundRect(inactive, Offset(trackFrom, y), Size(size.width - trackFrom, h), r)
                if (sweep != null) {
                    val at = sweep.value * size.width
                    val band = size.width * 0.25f
                    drawRoundRect(
                        Brush.horizontalGradient(0f to sheen.copy(alpha = 0f), 0.5f to sheen, 1f to sheen.copy(alpha = 0f), startX = at - band, endX = at + band),
                        Offset(0f, y), Size(size.width, h), r,
                    )
                    return@Canvas
                }
                if (loading) return@Canvas
                val bufferedTo = size.width * maxOf(b, f)
                if (bufferedTo > trackFrom) drawRoundRect(bufferedColor, Offset(trackFrom, y), Size(bufferedTo - trackFrom, h), r)
                if (amplitude > 0f) {
                    // Played part as a sine wave, a stroke as thick as the track.
                    val amp = h * 0.9f * amplitude
                    val length = 45.dp.toPx()
                    val phase = phaseState?.value ?: 0f
                    val mid = size.height / 2
                    val endX = size.width * f
                    fun waveY(x: Float) = mid + amp * sin(x / length * 2 * PI.toFloat() + phase)
                    wavePath.apply {
                        reset()
                        moveTo(0f, waveY(0f))
                        var x = 1f
                        while (x < endX) {
                            lineTo(x, waveY(x))
                            x += 1f
                        }
                        if (endX > 0f) lineTo(endX, waveY(endX))
                    }
                    if (gradient) drawPath(wavePath, Brush.horizontalGradient(gradientColors, endX = maxOf(size.width * f, 1f)), style = Stroke(width = h, cap = StrokeCap.Round, join = StrokeJoin.Round))
                    else drawPath(wavePath, active, style = Stroke(width = h, cap = StrokeCap.Round, join = StrokeJoin.Round))
                } else if (lineThumb && thumbRadius > 0.dp) {
                    // Clip the full capsule at the handle instead of rounding the
                    // played segment there. Its outer edge stays round; the join
                    // stays flush even with a thick track and a narrow line thumb.
                    clipRect(right = size.width * f) {
                        if (gradient) drawRoundRect(Brush.horizontalGradient(gradientColors, endX = maxOf(size.width * f, 1f)), Offset(0f, y), Size(size.width, h), r)
                        else drawRoundRect(active, Offset(0f, y), Size(size.width, h), r)
                    }
                } else if (gradient) {
                    drawRoundRect(Brush.horizontalGradient(gradientColors, endX = maxOf(size.width * f, 1f)), Offset(0f, y), Size(size.width * f, h), r)
                } else {
                    drawRoundRect(active, Offset(0f, y), Size(size.width * f, h), r)
                }
                // A small dot where each part of the song still to come begins. Ones already
                // played aren't drawn: cut into the played line (the wave above all) they read as breaks.
                if (durationMs > 0) {
                    val played = size.width * f
                    val clear = maxOf(thumbRadius.toPx(), h) + 2.dp.toPx()
                    shownMarks.forEach { ms ->
                        val x = size.width * (ms.toFloat() / durationMs)
                        if (x > played + clear && x < size.width - h) drawCircle(markDot, h * 0.32f, Offset(x, size.height / 2))
                    }
                }

                if (thumbRadius > 0.dp) {
                    val at = Offset(size.width * f, size.height / 2)
                    val thumbColor = when {
                        matte && gradient -> com.sonora.ui.theme.SonoraColors.PrismWhite
                        gradient -> gradientEnd
                        else -> active
                    }
                    if (lineThumb) {
                        // A short upright bar across the track, rounded at the ends.
                        val w = 3.dp.toPx()
                        val tall = thumbRadius.toPx() * 2.6f
                        drawRoundRect(thumbColor, Offset(at.x - w / 2f, at.y - tall / 2f), Size(w, tall), CornerRadius(w / 2f))
                        if (matte && gradient) {
                            drawRoundRect(Color.Black.copy(alpha = 0.28f), Offset(at.x - w / 2f, at.y - tall / 2f), Size(w, tall), CornerRadius(w / 2f), style = Stroke(0.75.dp.toPx()))
                        }
                    } else {
                        drawCircle(thumbColor, thumbRadius.toPx(), at)
                        if (matte && gradient) {
                            drawCircle(Color.Black.copy(alpha = 0.28f), thumbRadius.toPx(), at, style = Stroke(1.dp.toPx()))
                        }
                    }
                }
            }
        }
        if (fineScrubbing) Text("Fine scrubbing · ⅕ speed", style = MaterialTheme.typography.labelSmall)
        val elapsedSeconds by remember(durationMs) {
            derivedStateOf { (((dragFraction ?: heldFraction)?.times(durationMs)?.toLong() ?: position()) / 1000) }
        }
        if (showTimes && liveLocked) {
            val timeStyle = MaterialTheme.typography.labelMedium
            Row(
                Modifier.fillMaxWidth().padding(top = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Box(
                        Modifier
                            .size(7.dp)
                            .background(com.sonora.ui.theme.SonoraColors.StatusBroadcast, androidx.compose.foundation.shape.CircleShape),
                    )
                    Text(
                        "LIVE",
                        style = timeStyle,
                        color = if (matte) com.sonora.ui.theme.SonoraColors.AluminumLight else MaterialTheme.colorScheme.onSurface,
                        maxLines = 1,
                    )
                }
                quality?.let { Box(Modifier.weight(1f), contentAlignment = Alignment.Center) { it() } }
                Text(
                    "Station",
                    style = timeStyle,
                    color = if (matte) com.sonora.ui.theme.SonoraColors.Titanium else MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
        } else if (showTimes && look.seekbarTime != com.sonora.data.settings.SeekbarTime.HIDDEN) {
            val timeStyle = MaterialTheme.typography.labelMedium.copy(fontFeatureSettings = "tnum")
            val measurer = androidx.compose.ui.text.rememberTextMeasurer()
            val density = LocalDensity.current
            // Reserve identical, stable side columns using the whole track's length.
            // Seconds changing width must never push the quality label sideways.
            val timeWidth = remember(durationMs, timeStyle, density) {
                val sample = if (durationMs > 0) "-" + formatTime(durationMs) else "--:--"
                with(density) { (measurer.measure(sample, timeStyle).size.width + 8.dp.roundToPx()).toDp() }
            }
            val timeInk = if (matte) com.sonora.ui.theme.SonoraColors.Titanium else MaterialTheme.colorScheme.onSurfaceVariant
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                Text(if (loading) "--:--" else formatTime(elapsedSeconds * 1000), modifier = Modifier.width(timeWidth),
                    style = timeStyle, color = timeInk, maxLines = 1)
                // Keep this button below the seek target, including its minimum touch bounds.
                quality?.let { Box(Modifier.weight(1f), contentAlignment = Alignment.Center) { it() } }
                Text(
                    when {
                        durationMs <= 0 -> "--:--"
                        look.seekbarTime == com.sonora.data.settings.SeekbarTime.TOTAL -> formatTime(durationMs)
                        else -> "-" + formatTime((durationMs - elapsedSeconds * 1000).coerceAtLeast(0))
                    },
                    modifier = Modifier.width(timeWidth),
                    style = timeStyle,
                    textAlign = androidx.compose.ui.text.style.TextAlign.End,
                    color = timeInk,
                    maxLines = 1,
                )
            }
        }
        if (showTimes && !liveLocked && look.seekbarTime == com.sonora.data.settings.SeekbarTime.HIDDEN) quality?.let { Box(Modifier.fillMaxWidth().padding(top = 8.dp), contentAlignment = Alignment.Center) { it() } }
    }
}

/** The wave's travel, 0 to 2π, looping. */
@Composable
private fun rememberWavePhase(): androidx.compose.runtime.State<Float> =
    rememberInfiniteTransition(label = "wave")
        .animateFloat(0f, (2 * PI).toFloat(), infiniteRepeatable(tween(1_600, easing = LinearEasing)), label = "phase")

/** Now playing, above the dock: a card tinted with the cover's colour, with the song's progress as a ring around the play button. */
/** Commands for the mini player's one swipe-down writer (see MiniPlayer). */
internal sealed interface MiniDragCommand {
    data class Move(val y: Float) : MiniDragCommand
    data object SpringBack : MiniDragCommand
    data object Dismiss : MiniDragCommand
}
