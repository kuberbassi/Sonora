package com.sonora.ui.components

import com.sonora.ui.theme.AppShapes

import androidx.compose.ui.draw.shadow

import androidx.compose.foundation.indication
import kotlinx.coroutines.launch
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.material3.LocalTextStyle
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.animation.core.LinearEasing
import androidx.compose.runtime.collectAsState
import androidx.compose.ui.platform.LocalDensity
import com.sonora.data.settings.AppSettings
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import com.sonora.ui.theme.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import com.sonora.ui.theme.LocalTextDirectionHandled
import com.sonora.ui.theme.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.flow.collectLatest
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withLink
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.draw.drawWithContent
import coil3.compose.AsyncImage
import coil3.compose.AsyncImagePainter
import com.sonora.data.model.BrowseType
import com.sonora.data.model.CARD_ART_PX
import com.sonora.data.model.ROW_ART_PX
import com.sonora.data.model.Song
import com.sonora.data.download.DownloadState
import com.sonora.data.download.Downloads
import com.sonora.data.model.artworkAt
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.luminance
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons

/** Three bars bouncing out of phase; still when paused. */
@Composable
fun NowPlayingBars(playing: Boolean, color: Color, modifier: Modifier = Modifier) {
    if (playing) {
        val transition = rememberInfiniteTransition(label = "bars")
        val heights = listOf(0, 180, 360).map { delay ->
            transition.animateFloat(
                initialValue = 0.25f,
                targetValue = 1f,
                animationSpec = infiniteRepeatable(
                    tween(durationMillis = 420, delayMillis = delay, easing = LinearEasing),
                    RepeatMode.Reverse,
                ),
                label = "bar",
            )
        }
        Bars(color, modifier) { i -> heights[i].value }
    } else {
        // Paused: still bars, and no animation asking for frames.
        Bars(color, modifier) { 0.3f }
    }
}

/** Three bars drawn at the given heights; read while drawing, so only the draw repeats. */
@Composable
private fun Bars(color: Color, modifier: Modifier, height: (Int) -> Float) {
    Canvas(modifier.size(20.dp)) {
        val gap = 3.dp.toPx()
        val w = (size.width - gap * 2) / 3
        val r = CornerRadius(2.dp.toPx())
        repeat(3) { i ->
            val h = size.height * height(i)
            drawRoundRect(color, Offset(i * (w + gap), size.height - h), Size(w, h), r)
        }
    }
}

private class LoadingClock {
    var users by mutableIntStateOf(0)
    val phase = mutableFloatStateOf(0f)
}

private val LocalLoadingClock = staticCompositionLocalOf<LoadingClock?> { null }

/** One loading clock across all visible placeholders; idle screens request no frames. */
@Composable
internal fun SharedLoadingClock(content: @Composable () -> Unit) {
    if (LocalLoadingClock.current != null) {
        content()
        return
    }
    val clock = remember { LoadingClock() }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(clock, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            snapshotFlow { clock.users > 0 }.collectLatest { active ->
                if (active) {
                    while (true) androidx.compose.animation.core.withInfiniteAnimationFrameNanos {
                        clock.phase.floatValue = (android.os.SystemClock.uptimeMillis() % SHIMMER_MS) / SHIMMER_MS.toFloat()
                    }
                }
            }
        }
    }
    CompositionLocalProvider(LocalLoadingClock provides clock, content = content)
}

/**
 * A skeleton block standing in for content that is loading: a soft band of
 * light sweeps across it. The band is placed by the block's position on
 * screen and one clock, so every skeleton on a page shines as one sheet
 * rather than each on its own. Still when animations are reduced.
 */
@Composable
fun Placeholder(modifier: Modifier = Modifier, shape: Shape = MaterialTheme.shapes.small) {
    val ui by com.sonora.data.settings.AppSettings.ui.collectAsState()
    val base = MaterialTheme.colorScheme.surfaceContainerHighest
    val dark = MaterialTheme.colorScheme.surface.luminance() < 0.5f
    val sheen = Color.White.copy(alpha = if (dark) 0.07f else 0.55f)
    val screenPx = with(LocalDensity.current) { androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp.dp.toPx() }
    var left by remember { mutableFloatStateOf(0f) }
    // Only here to redraw every frame; the band's place comes from the shared clock.
    val clock = LocalLoadingClock.current
    val tick = if (ui.reduceAnimation) null else if (clock != null) {
        DisposableEffect(clock) {
            clock.users++
            onDispose { clock.users-- }
        }
        clock.phase
    } else rememberInfiniteTransition(label = "skeleton")
        .animateFloat(0f, 1f, infiniteRepeatable(tween(SHIMMER_MS.toInt(), easing = LinearEasing)), label = "tick")
    Box(
        modifier
            .onGloballyPositioned { left = it.positionInWindow().x }
            .clip(shape)
            .drawWithCache {
                val band = 220.dp.toPx()
                val brush = Brush.linearGradient(
                    0f to sheen.copy(alpha = 0f), 0.5f to sheen, 1f to sheen.copy(alpha = 0f),
                    start = Offset(-band / 2, 0f),
                    end = Offset(band / 2, size.height * 0.35f),
                )
                onDrawBehind {
                    drawRect(base)
                    if (tick == null) return@onDrawBehind
                    val pulse = tick.value
                    val phase = if (clock != null) pulse else (android.os.SystemClock.uptimeMillis() % SHIMMER_MS) / SHIMMER_MS.toFloat()
                    val x = -band + phase * (screenPx + band * 2) - left
                    // Move the cached shader rather than allocating a new gradient each frame.
                    translate(left = x) {
                        drawRect(brush, topLeft = Offset(-x, 0f), size = size)
                    }
                }
            },
    )
}

private const val SHIMMER_MS = 1_500L

@Composable
fun ShelfPlaceholder() {
    Column(Modifier.padding(vertical = 12.dp)) {
        Placeholder(Modifier.padding(start = 16.dp).width(160.dp).height(22.dp))
        Row(Modifier.padding(start = 16.dp, top = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            repeat(3) {
                Column {
                    Placeholder(Modifier.size(144.dp), MaterialTheme.shapes.medium)
                    Placeholder(Modifier.padding(top = 8.dp).width(110.dp).height(14.dp))
                }
            }
        }
    }
}

@Composable
fun SongRowPlaceholder() {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Placeholder(Modifier.size(52.dp))
        Column(Modifier.padding(start = 14.dp)) {
            Placeholder(Modifier.width(180.dp).height(14.dp))
            Placeholder(Modifier.padding(top = 6.dp).width(110.dp).height(12.dp))
        }
    }
}

/** Shown when a load fails: what happened, and a way to try again. */
@Composable
fun ErrorState(message: String, onRetry: () -> Unit, modifier: Modifier = Modifier) {
    MessageState(
        icon = ImageVector.vectorResource(AppIcons.CloudOff),
        title = "Couldn't load this",
        modifier = modifier,
        message = message,
        action = { FilledTonalButton(onClick = onRetry) { Text("Try again") } },
    )
}

@Composable
fun MessageState(
    icon: ImageVector,
    title: String,
    modifier: Modifier = Modifier,
    message: String? = null,
    action: (@Composable () -> Unit)? = null,
) {
    Column(
        modifier = modifier.fillMaxWidth().padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(
            Modifier.size(72.dp).clip(CircleShape).background(MaterialTheme.colorScheme.secondaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, null, tint = MaterialTheme.colorScheme.onSecondaryContainer, modifier = Modifier.size(34.dp))
        }
        Text(title, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
        if (!message.isNullOrBlank()) {
            Text(
                message,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
                maxLines = 4,
                overflow = TextOverflow.Ellipsis,
            )
        }
        action?.invoke()
    }
}

/**
 * Single-line text that scrolls when it doesn't fit, as on a car stereo. A
 * third of its width of space runs between the end and the start coming
 * round again, and both edges fade, so the two never read as one line
 * running into the next; text that fits sits still, unfaded.
 */
/**
 * Single-line text that scrolls when it doesn't fit, as on a car stereo. A
 * third of its width of space runs between the end and the start coming
 * round again; text that fits sits still, unfaded. The scroll is run here
 * rather than by basicMarquee, which never reports where it is: each edge
 * fades only while text is really cut there, so at rest the start of the
 * line is clear, and its fade returns as the line moves off it.
 */
/**
 * Single-line text that scrolls when it doesn't fit, as on a car stereo. A
 * third of its width of space runs between the end and the start coming
 * round again; text that fits sits still, unfaded. The scroll is run here
 * rather than by basicMarquee, which never reports where it is: each edge
 * fades only while text is really cut there, so at rest the start of the
 * line is clear, and its fade returns as the line moves off it.
 */
@Composable
fun MarqueeText(
    text: String,
    modifier: Modifier = Modifier,
    style: androidx.compose.ui.text.TextStyle = MaterialTheme.typography.bodyLarge,
    color: Color = Color.Unspecified,
) = MarqueeText(androidx.compose.ui.text.AnnotatedString(text), modifier, style, color)

@Composable
fun MarqueeText(
    text: androidx.compose.ui.text.AnnotatedString,
    modifier: Modifier = Modifier,
    style: androidx.compose.ui.text.TextStyle = MaterialTheme.typography.bodyLarge,
    color: Color = Color.Unspecified,
) {
    val measurer = androidx.compose.ui.text.rememberTextMeasurer()
    androidx.compose.foundation.layout.BoxWithConstraints(modifier) {
        androidx.compose.runtime.CompositionLocalProvider(LocalTextDirectionHandled provides true) {
            val textWidth = remember(text, style) { measurer.measure(text, style, maxLines = 1, softWrap = false).size.width }
            // The text's own direction, not the layout's: an Arabic title in an
            // otherwise left-to-right screen still begins at the right, and its
            // marquee has to rest and run from there (see below).
            val rtl = remember(text) { isRtlText(text.text) }
            val overflows = constraints.hasBoundedWidth && textWidth > constraints.maxWidth
            if (!overflows) {
                Text(text, style = style, color = color, maxLines = 1)
            } else {
                val containerWidth = constraints.maxWidth
                val totalWidth = textWidth + containerWidth / 3
                val fade = with(androidx.compose.ui.platform.LocalDensity.current) { MARQUEE_FADE.toPx() }
                var phase by remember(text, containerWidth) { mutableFloatStateOf(0f) }
                val velocityPx = with(androidx.compose.ui.platform.LocalDensity.current) { 50.dp.toPx() }
                LaunchedEffect(text, style, containerWidth) {
                    while (true) {
                        // Resting at the start is a plain wait: frames are asked for only while the
                        // text moves, so a long title on screen doesn't keep the app drawing.
                        phase = 0f
                        kotlinx.coroutines.delay(1_500)
                        val start = androidx.compose.runtime.withFrameNanos { it }
                        var p = 0f
                        while (p < totalWidth) {
                            androidx.compose.runtime.withFrameNanos { frame ->
                                p = (frame - start) / 1e9f * velocityPx
                                phase = p.coerceAtMost(totalWidth.toFloat())
                            }
                        }
                    }
                }
                val leftCut by remember(text, containerWidth) { derivedStateOf { phase > 0.5f && phase < textWidth } }
                val rightCut by remember(text, containerWidth) { derivedStateOf { phase + containerWidth < textWidth || phase > totalWidth - containerWidth } }
                val leftFade by androidx.compose.animation.core.animateFloatAsState(if (if (rtl) rightCut else leftCut) 1f else 0f, androidx.compose.animation.core.tween(150), label = "marqueeLeftFade")
                val rightFade by androidx.compose.animation.core.animateFloatAsState(if (if (rtl) leftCut else rightCut) 1f else 0f, androidx.compose.animation.core.tween(150), label = "marqueeRightFade")
                androidx.compose.foundation.layout.Box(
                    Modifier
                        .fillMaxWidth()
                        .clipToBounds()
                        .graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }
                        .drawWithContent {
                            drawContent()
                            val edge = (fade / size.width).coerceIn(0f, 0.5f)
                            drawRect(
                                androidx.compose.ui.graphics.Brush.horizontalGradient(
                                    0f to Color.Black.copy(alpha = 1f - leftFade), edge to Color.Black, 1f - edge to Color.Black, 1f to Color.Black.copy(alpha = 1f - rightFade),
                                ),
                                blendMode = androidx.compose.ui.graphics.BlendMode.DstIn,
                            )
                        }
                ) {
                    Text(
                        text, style = style, color = color, maxLines = 1, softWrap = false,
                        modifier = Modifier
                            .wrapContentWidth(androidx.compose.ui.Alignment.Start, unbounded = true)
                            .offset { androidx.compose.ui.unit.IntOffset(if (rtl) (containerWidth - textWidth + phase).toInt() else -phase.toInt(), 0) }
                    )
                    Text(
                        text, style = style, color = color, maxLines = 1, softWrap = false,
                        modifier = Modifier
                            .wrapContentWidth(androidx.compose.ui.Alignment.Start, unbounded = true)
                            .offset { androidx.compose.ui.unit.IntOffset(if (rtl) (containerWidth - textWidth + phase - totalWidth).toInt() else (totalWidth - phase).toInt(), 0) }
                    )
                }
            }
        }
    }
}

/** How far in from each edge scrolling text fades. */
private val MARQUEE_FADE = 14.dp

/** Whether [text] runs right-to-left: its first strong letter decides, as the bidi algorithm would. */
internal fun isRtlText(text: String): Boolean {
    for (ch in text) {
        when (Character.getDirectionality(ch)) {
            Character.DIRECTIONALITY_LEFT_TO_RIGHT -> return false
            Character.DIRECTIONALITY_RIGHT_TO_LEFT, Character.DIRECTIONALITY_RIGHT_TO_LEFT_ARABIC -> return true
        }
    }
    return false
}

/**
 * combinedClickable for an item whose long press opens a menu. A tap ripples as usual;
 * a long press stops the ripple as the menu opens. Held through the menu, the ripple
 * was still fading on the item when the lifted copy settled back onto it.
 */
@Composable
fun Modifier.menuClickable(onClick: () -> Unit, onLongClick: (() -> Unit)?): Modifier {
    val pressed = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    val shown = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    val current = remember { arrayOfNulls<androidx.compose.foundation.interaction.PressInteraction.Press>(1) }
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    androidx.compose.runtime.LaunchedEffect(pressed) {
        pressed.interactions.collect { i ->
            when (i) {
                is androidx.compose.foundation.interaction.PressInteraction.Press -> { current[0] = i; shown.emit(i) }
                is androidx.compose.foundation.interaction.PressInteraction.Release ->
                    if (current[0] === i.press) { current[0] = null; shown.emit(i) }
                is androidx.compose.foundation.interaction.PressInteraction.Cancel ->
                    if (current[0] === i.press) { current[0] = null; shown.emit(i) }
                else -> shown.emit(i)
            }
        }
    }
    return this
        // The app's own: a ripple on a phone, the focus ring on a TV.
        .indication(shown, androidx.compose.foundation.LocalIndication.current)
        .combinedClickable(
            interactionSource = pressed,
            indication = null,
            onLongClick = onLongClick?.let { long ->
                {
                    current[0]?.let { press ->
                        current[0] = null
                        scope.launch { shown.emit(androidx.compose.foundation.interaction.PressInteraction.Cancel(press)) }
                    }
                    long()
                }
            },
            onClick = onClick,
        )
}
