package com.sonora.ui.wrapped

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sonora.data.history.Wrapped
import com.sonora.i18n.Tr
import com.sonora.ui.components.Haptics.Cue
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.theme.Icon
import com.sonora.ui.theme.Outfit
import com.sonora.ui.theme.Text
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.random.Random

// ---- Type and motion ---------------------------------------------------------

internal val Ease = CubicBezierEasing(0.2f, 0f, 0f, 1f)
internal val Overshoot = CubicBezierEasing(0.34f, 1.45f, 0.64f, 1f)
internal val Soft = Color.White.copy(alpha = 0.72f)

/** The story's type: the app's own sans, white, set tight. */
internal fun type(size: TextUnit, weight: FontWeight = FontWeight.Bold, color: Color = Color.White) = TextStyle(
    color = color,
    fontFamily = Outfit,
    fontWeight = weight,
    fontSize = size,
    lineHeight = size * 1.12f,
    letterSpacing = (-0.012f * size.value).sp,
)

/**
 * Milliseconds since the page came in, running on to [endMs]; at [endMs] at once with less
 * motion. The clock stands still while the page is held, and the page's [cues] (with a soft
 * tap as it arrives) play from the same clock, so what's felt keeps time with what's shown.
 * Nothing is felt with less motion, in the shared picture, or where no one asked for feels.
 */
@Composable
internal fun timeline(endMs: Int, still: Boolean, cues: StoryCues.() -> Unit = {}): Float {
    val mode by rememberUpdatedState(LocalStoryMode.current)
    val quiet = still || mode.still
    var t by remember { mutableFloatStateOf(if (quiet) endMs.toFloat() else 0f) }
    val plan by rememberUpdatedState(cues)
    LaunchedEffect(quiet) {
        if (quiet) { t = endMs.toFloat(); return@LaunchedEffect }
        val clock = StoryClock(endMs.toFloat())
        val feel = mode.feel
        val moments = feel?.let { StoryCues().apply { at(0, Cue.SOFT); plan() } }
        while (!clock.done) {
            val now = withFrameMillis { it }
            val paused = mode.held()
            t = clock.frame(now, paused)
            moments?.advance(t, paused)?.let { feel(it) }
        }
    }
    return t
}

/** How far a step that starts at [startMs] and takes [lengthMs] has got at [t], eased. */
internal fun step(t: Float, startMs: Int, lengthMs: Int, easing: Easing = Ease): Float =
    easing.transform(((t - startMs) / lengthMs).coerceIn(0f, 1f))

/** A slow loop from 0 to 1 every [ms], for drifting and turning; still at [rest] with less motion. */
@Composable
internal fun loop(ms: Int, still: Boolean, rest: Float = 0.1f, mode: RepeatMode = RepeatMode.Restart): Float {
    if (still || LocalStoryMode.current.still) return rest
    val v by rememberInfiniteTransition(label = "loop").animateFloat(0f, 1f, infiniteRepeatable(tween(ms, easing = LinearEasing), mode), label = "t")
    return v
}

/** Fades up from a little below as [v] goes 0 to 1. */
internal fun Modifier.rise(v: Float) = graphicsLayer {
    alpha = v.coerceIn(0f, 1f)
    translationY = (1f - v) * 22.dp.toPx()
}

/** A page's heading: large, at the top, two lines at most. */
@Composable
internal fun Heading(text: String, t: Float, k: Float, modifier: Modifier = Modifier) {
    Text(text, style = type(29.sp * k, FontWeight.SemiBold), maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = modifier.rise(step(t, 0, 600)))
}

/** [line] with [bold] (its first time in it) set heavier, the rest soft. */
@Composable
internal fun Line(line: String, bold: String, k: Float, modifier: Modifier = Modifier) {
    val text = remember(line, bold) {
        buildAnnotatedString {
            val at = line.indexOf(bold).takeIf { bold.isNotEmpty() } ?: -1
            if (at < 0) append(line) else {
                append(line.substring(0, at))
                withStyle(SpanStyle(fontWeight = FontWeight.Bold, color = Color.White)) { append(bold) }
                append(line.substring(at + bold.length))
            }
        }
    }
    Text(text, style = type(18.sp * k, FontWeight.Normal, Soft).copy(lineHeight = 24.sp * k), modifier = modifier)
}

/** A cover asked for at a size that stays sharp when shown big. */
internal fun hiRes(url: String?): String? = url?.replace(Regex("""=w\d+-h\d+"""), "=w544-h544")

internal fun plays(n: Int) = if (n == 1) Tr.t("1 play") else Tr.f("{0} plays", n)
internal fun minutes(n: Long) = if (n == 1L) Tr.t("1 minute") else Tr.f("{0} minutes", "%,d".format(n))

internal fun hourName(h: Int): String = when {
    h == 0 -> "12 am"
    h < 12 -> Tr.f("{0} am", h)
    h == 12 -> "12 pm"
    else -> Tr.f("{0} pm", h - 12)
}

/** Small bright specks flung out from [center] and falling away as [p] goes 0 to 1. */
internal fun DrawScope.burst(center: Offset, radius: Float, p: Float, colors: List<Color>, seed: Int) {
    if (p <= 0f || p >= 1f) return
    val random = Random(seed)
    val out = 1f - (1f - p) * (1f - p) * (1f - p)
    repeat(48) { i ->
        val angle = random.nextFloat() * 2f * PI.toFloat()
        val reach = radius * (0.35f + random.nextFloat() * 0.85f)
        val r = (1.4f + random.nextFloat() * 2.8f) * density
        val at = Offset(center.x + cos(angle) * reach * out, center.y + sin(angle) * reach * out + radius * 0.35f * p * p)
        drawCircle(colors[i % colors.size].copy(alpha = (1f - p) * (0.6f + 0.4f * random.nextFloat())), r, at)
    }
}

/**
 * Bars for how the listening spread out (months, hours, weekdays), drawn as both stories draw
 * their charts: rounded, in the page's accent, the busiest white, with [caption] at the top
 * right; they grow in as [grow] goes 0 to 1. [chart] is how tall the bars may get.
 */
@Composable
internal fun StoryBars(
    title: String, values: List<Long>, labels: List<String>, look: Palette, k: Float, chart: Dp, grow: Float,
    modifier: Modifier = Modifier, labelEvery: Int = 1, caption: String? = null,
) {
    val top = values.maxOrNull()?.takeIf { it > 0 } ?: 1L
    val peak = values.indexOf(values.maxOrNull())
    val gapDp = if (values.size > 12) 3.dp else 6.dp * k
    Column(modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(title, style = type(15.sp * k, FontWeight.SemiBold, Soft), modifier = Modifier.weight(1f), maxLines = 1)
            if (caption != null) Text(caption, style = type(15.sp * k, FontWeight.SemiBold, look.accent), maxLines = 1)
        }
        Canvas(Modifier.fillMaxWidth().padding(top = 12.dp * k).height(chart)) {
            val gap = gapDp.toPx()
            val bw = (size.width - gap * (values.size - 1)) / values.size
            val r = minOf(bw / 2f, 6.dp.toPx())
            drawLine(Color.White.copy(alpha = 0.14f), Offset(0f, size.height), Offset(size.width, size.height), 1.dp.toPx())
            values.forEachIndexed { i, v ->
                val f = v.toFloat() / top
                // Each bar grows a moment after the one before it.
                val g = ((grow * (values.size + 4) - i) / 5f).coerceIn(0f, 1f)
                val bh = maxOf(size.height * f * Ease.transform(g), r * 2)
                val color = when {
                    i == peak && v > 0 -> Color.White
                    v > 0 -> look.accent.copy(alpha = 0.35f + 0.45f * f)
                    else -> Color.White.copy(alpha = 0.12f)
                }
                drawRoundRect(color.copy(alpha = color.alpha * (0.3f + 0.7f * g)), Offset(i * (bw + gap), size.height - bh), Size(bw, bh), CornerRadius(r))
            }
        }
        // One label for each group of bars, as wide as the group.
        Row(Modifier.fillMaxWidth().padding(top = 8.dp * k), horizontalArrangement = Arrangement.spacedBy(gapDp)) {
            labels.chunked(labelEvery).forEach { group ->
                Text(
                    group.first(), Modifier.weight(group.size.toFloat()),
                    style = type(12.sp * k, FontWeight.Medium, Color.White.copy(alpha = 0.6f)).copy(textAlign = if (labelEvery == 1) TextAlign.Center else TextAlign.Start),
                    maxLines = 1, softWrap = false,
                )
            }
        }
    }
}

/** When each bar of [n] grows in, for its tick: the same spread as [StoryBars] draws, over [lengthMs] from [fromMs]. */
internal fun barTimes(n: Int, fromMs: Int, lengthMs: Int): List<Int> = List(n) { i -> fromMs + (lengthMs * (i + 0.5f) / (n + 4)).toInt() }

// ---- 1. The year, over a wall of covers --------------------------------------

@Composable
internal fun IntroSlide(s: Wrapped.Summary, period: WrappedPeriod, year: Int, look: Palette, still: Boolean, onPeriod: (WrappedPeriod) -> Unit) {
    val sharing = LocalStoryMode.current.sharing
    val t = timeline(2_600, still) {
        // The wall comes in with a rumble; the year lands with a thud as its burst goes off.
        if (s.covers.isNotEmpty()) at(0, Cue.RUMBLE)
        at(900, Cue.THUD)
        at(1_300, Cue.TICK)
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val room = Room(maxWidth, maxHeight)
        val k = room.k
        if (s.covers.isNotEmpty()) {
            val rows = if (maxHeight > 560.dp) 5 else 4
            val tile = minOf(maxWidth / 3.2f, maxHeight * 0.7f / rows / 1.12f).coerceIn(56.dp, 150.dp)
            CoverWall(
                s.covers, still,
                Modifier.align(Alignment.Center).requiredSize(maxWidth + 120.dp, maxHeight)
                    .graphicsLayer {
                        val v = step(t, 0, 1_400)
                        alpha = v
                        val z = 1.12f - 0.12f * v
                        scaleX = z
                        scaleY = z
                    },
                tile = tile, rows = rows, fade = true,
            )
        }
        Heading(
            when (period) {
                WrappedPeriod.YEAR -> Tr.f("Your {0} in Sonora", year)
                WrappedPeriod.MONTH -> "Your last 30 days in Sonora"
                WrappedPeriod.ALL -> "All your time in Sonora"
            },
            t, k, Modifier.align(Alignment.TopStart),
        )
        val big = when (period) {
            WrappedPeriod.YEAR -> "$year"
            WrappedPeriod.MONTH -> Tr.t("30 days")
            WrappedPeriod.ALL -> Tr.t("All time")
        }
        val land = step(t, 500, 900, Overshoot)
        val bigSize = fitted(big, FontWeight.ExtraBold, maxWidth * 0.94f, cap = 180.sp * k, floor = 48f)
        val burstSide = maxWidth * 0.9f
        Box(Modifier.align(Alignment.Center), contentAlignment = Alignment.Center) {
            Canvas(Modifier.size(burstSide)) {
                burst(center, size.minDimension * 0.6f, ((t - 900f) / 1_400f), listOf(look.accent, Color.White, look.glow), 3)
            }
            Text(
                big,
                style = type(bigSize, FontWeight.ExtraBold).copy(shadow = Shadow(Color.Black.copy(alpha = 0.55f), Offset(0f, 8f), 36f), textAlign = TextAlign.Center),
                maxLines = 1, softWrap = false,
                modifier = Modifier.graphicsLayer {
                    alpha = step(t, 500, 500)
                    val z = 0.82f + 0.18f * land
                    scaleX = z
                    scaleY = z
                },
            )
        }
        Column(Modifier.align(Alignment.BottomStart).fillMaxWidth().rise(step(t, 1_300, 700))) {
            Text(
                when {
                    s.isEmpty -> "Nothing played here yet. Play some music and come back for your story."
                    period == WrappedPeriod.YEAR -> "Here's how your year sounded."
                    period == WrappedPeriod.MONTH -> "Here's how your month sounded."
                    else -> "Here's how it all sounded."
                },
                style = type(20.sp * k, FontWeight.Medium, Color.White).copy(lineHeight = 26.sp * k),
                modifier = Modifier.padding(end = if (sharing) 0.dp else 56.dp),
            )
            if (!sharing) {
                Spacer(Modifier.height(16.dp * k))
                // The chips take their own taps (and the gaps between them), so the story doesn't turn.
                Row(Modifier.pointerInput(Unit) { detectTapGestures { } }, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    WrappedPeriod.entries.forEach { p ->
                        val on = p == period
                        Text(
                            p.label,
                            style = type(14.sp * k, FontWeight.Medium, if (on) look.bottom else Color.White),
                            maxLines = 1,
                            modifier = Modifier
                                .clip(CircleShape)
                                .then(if (on) Modifier.background(Color.White) else Modifier.border(1.dp, Color.White.copy(alpha = 0.35f), CircleShape))
                                .clickable { onPeriod(p) }
                                .padding(horizontal = 14.dp * k, vertical = 8.dp * k),
                        )
                    }
                }
            }
        }
    }
}

/** How fast each row of the cover wall runs along its rail, in dp a second. */
internal const val WALL_SPEED_DP = 22f

/**
 * Where the tile at [col] of a row sits along its rail, in px from the band's left edge, after
 * the rail has run [travel] px [way] (+1 right, -1 left). The row is [count] tiles of [pitch]
 * each, laid end to end round a loop, so a tile leaving one end comes back in at the other:
 * the result is always in [-pitch, pitch * (count - 1)).
 */
internal fun railX(col: Int, count: Int, pitch: Float, stagger: Float, travel: Float, way: Float): Float {
    val span = pitch * count
    val x = col * pitch + stagger + travel * way + pitch
    return ((x % span) + span) % span - pitch
}

/**
 * The covers played most, laid out as a wall turned a little off square. Each row runs
 * steadily along its own rail, the rows taking turns going right and left, and a cover leaving
 * one end comes round again at the other. The rail's distance is kept outside composition and
 * read only where the tiles are drawn, in whole fractions of a pixel: rounded to whole pixels at
 * this slow pace the rows stepped a pixel at a time, which on a tilted wall read as shaking.
 */
@Composable
internal fun CoverWall(covers: List<String>, still: Boolean, modifier: Modifier, tile: Dp = 84.dp, rows: Int = 4, fade: Boolean = false) {
    val gap = tile * 0.12f
    val pitch = tile + gap
    // Two more tiles than the band is wide, so one can wrap round out of sight at each end.
    val perRow = 11
    val travel = remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    val quiet = still || LocalStoryMode.current.still
    if (!quiet) LaunchedEffect(Unit) {
        var last = androidx.compose.runtime.withFrameNanos { it }
        while (true) {
            androidx.compose.runtime.withFrameNanos { now ->
                travel.floatValue += (now - last) / 1_000_000_000f * WALL_SPEED_DP
                last = now
            }
        }
    }
    Box(
        modifier.then(
            // With [fade], the wall melts away toward its top and foot, so the heading and the
            // words under it read clear of the covers on the page's own wash.
            if (!fade) Modifier else Modifier
                .graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }
                .drawWithContent {
                    drawContent()
                    drawRect(
                        Brush.verticalGradient(0f to Color.Transparent, 0.2f to Color.Black, 0.76f to Color.Black, 0.96f to Color.Transparent),
                        blendMode = androidx.compose.ui.graphics.BlendMode.DstIn,
                    )
                },
        ),
        contentAlignment = Alignment.Center,
    ) {
        // A band of rows, not a full page: its slanted edges show it's turned.
        Box(Modifier.requiredSize(pitch * (perRow - 2), pitch * rows).graphicsLayer { rotationZ = -13f }) {
            for (row in 0 until rows) {
                val way = if (row % 2 == 0) 1f else -1f
                for (col in 0 until perRow) {
                    val url = covers[(col * 2 + row * 3) % covers.size]
                    ArtTile(
                        hiRes(url), "",
                        Modifier
                            .offset { IntOffset(0, (pitch * row).roundToPx()) }
                            .graphicsLayer {
                                translationX = railX(col, perRow, pitch.toPx(), pitch.toPx() * 0.45f * row, travel.floatValue.dp.toPx(), way)
                            }
                            .size(tile)
                            .shadow(10.dp, RoundedCornerShape(tile * 0.1f)),
                        RoundedCornerShape(tile * 0.1f),
                    )
                }
            }
        }
        // A soft shade in the middle, so the year reads over any covers.
        Canvas(Modifier.fillMaxSize()) {
            drawRect(Brush.radialGradient(listOf(Color.Black.copy(alpha = 0.5f), Color.Transparent), center, size.minDimension * 0.6f))
        }
    }
}

// ---- 2. Minutes ----------------------------------------------------------------

@Composable
internal fun MinutesSlide(s: Wrapped.Summary, period: WrappedPeriod, look: Palette, still: Boolean) {
    val byMonth = period != WrappedPeriod.MONTH && s.months.count { it.second > 0 } >= 2
    val bars = if (byMonth) s.months.size else 24
    val t = timeline(3_200, still) {
        // The number ticks as it climbs and clicks as it lands; each bar ticks as it grows.
        count(300, 2_200, notches = 26)
        barTimes(bars, 1_600, 1_100).forEachIndexed { i, ms -> if (byMonth || i % 3 == 0) at(ms, Cue.TICK) }
        at(2_300, Cue.TICK)
    }
    val spin = loop(24_000, still)
    val hours = s.minutes / 60
    StoryLayout(
        heading = { room ->
            Heading(
                when (period) {
                    WrappedPeriod.YEAR -> "Your time with music this year"
                    WrappedPeriod.MONTH -> "Your time with music, last 30 days"
                    WrappedPeriod.ALL -> "Your time with music, all told"
                },
                t, room.k,
            )
        },
        foot = { room ->
            val k = room.k
            val chart = (room.height * 0.22f).coerceIn(72.dp, 220.dp)
            val grow = step(t, 1_600, 1_100, LinearEasing)
            if (byMonth) {
                val peak = s.months.maxByOrNull { it.second }?.first.orEmpty()
                StoryBars(
                    Tr.t("Month by month"), s.months.map { it.second }, s.months.map { it.first.take(1) }, look, k, chart, grow,
                    Modifier.rise(step(t, 1_500, 700)), caption = Tr.f("Most in {0}", peak),
                )
            } else {
                val peak = s.hours.indices.maxByOrNull { s.hours[it] } ?: 0
                StoryBars(
                    Tr.t("Hour by hour"), s.hours, HOURS, look, k, chart, grow,
                    Modifier.rise(step(t, 1_500, 700)), labelEvery = 6, caption = Tr.f("Most at {0}", hourName(peak)),
                )
            }
        },
    ) { room ->
        val k = room.k
        // Thin rings turning round the number, each its own way and pace.
        Canvas(Modifier.matchParentSize()) {
            val c = Offset(size.width * 0.62f, size.height * 0.46f)
            val w = 1.5.dp.toPx()
            val unit = minOf(size.width, size.height * 1.1f)
            val draw = step(t, 200, 1_600)
            listOf(Triple(0.46f, 1f, 260f), Triple(0.34f, -1.6f, 300f), Triple(0.55f, 0.7f, 130f), Triple(0.55f, 0.7f, 70f)).forEachIndexed { i, (f, speed, sweep) ->
                val r = unit * f
                val start = spin * 360f * speed + i * 90f + (if (i == 3) 190f else 0f)
                drawArc(look.accent.copy(alpha = 0.5f), start, sweep * draw, false, Offset(c.x - r, c.y - r), Size(r * 2, r * 2), style = Stroke(w, cap = StrokeCap.Round))
            }
        }
        val full = "%,d".format(s.minutes)
        val size = fitted(full, FontWeight.ExtraBold, maxWidth, maxHeight * 0.42f, cap = 190.sp * k, floor = 48f)
        val count = (s.minutes * step(t, 300, 2_200)).toLong()
        Column(Modifier.fillMaxWidth()) {
            Text(
                "%,d".format(count),
                style = type(size, FontWeight.ExtraBold).copy(shadow = Shadow(Color.Black.copy(alpha = 0.3f), Offset(0f, 4f), 20f)),
                maxLines = 1, softWrap = false, modifier = Modifier.rise(step(t, 200, 600)),
            )
            Text(if (s.minutes == 1L) Tr.t("minute") else Tr.t("minutes"), style = type(38.sp * k, FontWeight.SemiBold, look.accent), modifier = Modifier.offset(y = (-6).dp * k).rise(step(t, 400, 600)))
            Spacer(Modifier.height(18.dp * k))
            val v = step(t, 2_300, 700)
            when {
                hours >= 48 -> Line(Tr.f("That's {0} hours, about {1} days.", "%,d".format(hours), hours / 24), "%,d".format(hours), k, Modifier.rise(v))
                hours >= 2 -> Line(Tr.f("That's about {0} hours.", hours), "$hours", k, Modifier.rise(v))
                else -> Line(Tr.t("A good start."), "", k, Modifier.rise(v))
            }
        }
    }
}

private val HOURS = List(24) { h -> when (h) { 0 -> "12a"; 12 -> "12p"; else -> if (h < 12) "${h}a" else "${h - 12}p" } }

// ---- 3. The biggest day ------------------------------------------------------

@Composable
internal fun DaySlide(s: Wrapped.Summary, period: WrappedPeriod, now: Long, look: Palette, still: Boolean) {
    val day = s.busiestDayMs ?: return
    val t = timeline(3_000, still) {
        // A tick as each month's column comes in, a click as the day lights up.
        each(500, 1_400 / 12, 12)
        at(1_700, Cue.CLICK)
        at(1_900, Cue.TICK)
    }
    val pulse = loop(1_800, still, 0.35f)
    val grid = remember(s, period, now) { Wrapped.yearGrid(s.days, gridStart(period, s.sinceMs, now, day)) }
    val max = remember(s) { (s.days.values.maxOrNull() ?: 1L).coerceAtLeast(1L) }
    StoryLayout(
        heading = { room ->
            val k = room.k
            Heading("The day you played the most", t, k)
            Spacer(Modifier.height(10.dp * k))
            Text(SimpleDateFormat("EEEE", Locale.getDefault()).format(Date(day)), style = type(19.sp * k, FontWeight.Medium, Soft), modifier = Modifier.rise(step(t, 250, 650)))
            val date = SimpleDateFormat("d MMMM", Locale.getDefault()).format(Date(day))
            Text(date, style = type(fitted(date, FontWeight.Bold, room.width, cap = 64.sp * k), FontWeight.Bold, look.accent), maxLines = 1, softWrap = false, modifier = Modifier.rise(step(t, 300, 650)))
        },
        foot = { room ->
            Figures(
                listOf(
                    s.busiestDayMinutes to Tr.t("minutes that day"),
                    s.days.size.toLong() to Tr.t("days with music"),
                    s.streakDays.toLong() to Tr.t("days in a row"),
                ),
                room.k, step(t, 1_900, 900), Modifier.rise(step(t, 1_900, 700)), accent = look.accent,
            )
        },
    ) { room ->
        // The months side by side, their days running down: the year as one tall calendar.
        val k = room.k
        val sweep = step(t, 500, 1_400, LinearEasing)
        val lit = step(t, 1_700, 600)
        val labelH = 22.dp * k
        val stepX = maxWidth / 12
        val stepY = minOf((maxHeight - labelH) / 31, stepX * 0.8f)
        Column(Modifier.width(maxWidth)) {
            Row(Modifier.fillMaxWidth().height(labelH)) {
                grid.forEachIndexed { r, m ->
                    Text(
                        m.name.take(1), Modifier.weight(1f),
                        style = type(13.sp * k, FontWeight.SemiBold, Color.White.copy(alpha = 0.6f * (sweep * 12 - r).coerceIn(0f, 1f))).copy(textAlign = TextAlign.Center),
                        maxLines = 1,
                    )
                }
            }
            Canvas(Modifier.fillMaxWidth().height(stepY * 31)) {
                val cw = stepX.toPx() * 0.8f
                val ch = stepY.toPx() * 0.7f
                val corner = CornerRadius(minOf(cw, ch) * 0.4f)
                var mark: Offset? = null
                grid.forEachIndexed { r, m ->
                    val x = stepX.toPx() * r + (stepX.toPx() - cw) / 2
                    m.minutes.forEachIndexed { d, mins ->
                        val shown = ((sweep * 12 - r) * 1.6f - d / 31f * 0.6f).coerceIn(0f, 1f)
                        if (shown <= 0f) return@forEachIndexed
                        val y = stepY.toPx() * d + (stepY.toPx() - ch) / 2
                        val start = m.startMs + d * DAY_MS
                        val isDay = kotlin.math.abs(start - day) < DAY_MS / 2
                        val color = when {
                            isDay -> lerp(look.accent, Color.White, lit)
                            mins > 0 -> look.accent.copy(alpha = 0.25f + 0.7f * sqrt(mins.toFloat() / max))
                            start > now -> Color.White.copy(alpha = 0.04f)
                            else -> Color.White.copy(alpha = 0.10f)
                        }
                        drawRoundRect(color.copy(alpha = color.alpha * shown), Offset(x, y), Size(cw, ch), corner)
                        if (isDay) mark = Offset(x + cw / 2, y + ch / 2)
                    }
                }
                mark?.let { c ->
                    if (lit > 0f) {
                        drawCircle(Color.White.copy(alpha = 0.6f * (1f - pulse) * lit), cw * (0.7f + 1.4f * pulse), c, style = Stroke(1.5.dp.toPx()))
                        drawCircle(Color.White.copy(alpha = 0.4f * lit), cw * 0.95f, c, style = Stroke(1.dp.toPx()))
                    }
                }
            }
        }
    }
}

private const val DAY_MS = 24L * 60 * 60 * 1000

/** The first month of the day grid: January for the year, else the twelve months up to now (or up to the biggest day, if that's older). */
private fun gridStart(period: WrappedPeriod, since: Long, now: Long, day: Long): Long {
    if (period == WrappedPeriod.YEAR) return since
    val c = Calendar.getInstance().apply { timeInMillis = now; add(Calendar.MONTH, -11); set(Calendar.DAY_OF_MONTH, 1) }
    if (day >= c.timeInMillis) return c.timeInMillis
    return Calendar.getInstance().apply { timeInMillis = day; add(Calendar.MONTH, -11) }.timeInMillis
}

// ---- 4. The hour -------------------------------------------------------------

@Composable
internal fun ClockSlide(s: Wrapped.Summary, look: Palette, still: Boolean) {
    val t = timeline(3_000, still) {
        // A tick at each quarter of the dial as it sweeps round, a click as the hour lights.
        each(250, 350, 4)
        at(1_600, Cue.CLICK)
        at(1_800, Cue.TICK)
    }
    val max = (s.hours.maxOrNull() ?: 0L).coerceAtLeast(1L).toFloat()
    val measurer = rememberTextMeasurer()
    StoryLayout(
        heading = { room -> Heading("You listened most around", t, room.k) },
        foot = { room ->
            val k = room.k
            Column(Modifier.rise(step(t, 1_800, 700))) {
                Text(s.clock.title, style = type(fitted(s.clock.title, FontWeight.Bold, room.width, cap = 54.sp * k), FontWeight.Bold, look.accent), maxLines = 1)
                Spacer(Modifier.height(4.dp * k))
                Text(s.clock.line, style = type(18.sp * k, FontWeight.Normal, Soft).copy(lineHeight = 24.sp * k))
                // How much of the listening fell in those hours.
                val all = s.hours.sum().coerceAtLeast(1L)
                val share = (s.clock.hours.sumOf { s.hours[it] } * 100 / all).toInt()
                Spacer(Modifier.height(18.dp * k))
                Figures(
                    listOf(share.toLong() to Tr.t("of your listening"), s.hours[s.clockHour] * 100 / all to Tr.f("at {0} alone", hourName(s.clockHour))),
                    k, step(t, 1_900, 800), accent = look.accent, unit = "%",
                )
            }
        },
    ) { room ->
        val k = room.k
        val side = minOf(maxWidth, maxHeight)
        Box(Modifier.size(side), contentAlignment = Alignment.Center) {
            val sweep = step(t, 250, 1_400, LinearEasing)
            val lit = step(t, 1_600, 500)
            val labelStyle = type(13.sp * k, FontWeight.SemiBold, Color.White.copy(alpha = 0.6f))
            Canvas(Modifier.fillMaxSize()) {
                val r = size.minDimension / 2f * 0.8f
                val inner = r * 0.5f
                val ticks = 48
                for (k2 in 0 until ticks) {
                    val shown = (sweep * ticks - k2).coerceIn(0f, 1f)
                    if (shown <= 0f) continue
                    val h = k2 / 2
                    val v = if (k2 % 2 == 0) s.hours[h] / max else (s.hours[h] + s.hours[(h + 1) % 24]) / 2f / max
                    // Midnight at the top, round like a clock.
                    val angle = k2 / ticks.toFloat() * 2f * PI.toFloat() - PI.toFloat() / 2f
                    val len = (r - inner) * (0.16f + 0.84f * v) * (0.6f + 0.4f * shown)
                    val start = Offset(center.x + inner * cos(angle), center.y + inner * sin(angle))
                    val end = Offset(center.x + (inner + len) * cos(angle), center.y + (inner + len) * sin(angle))
                    val peak = k2 == s.clockHour * 2
                    val color = if (peak) lerp(Color.White.copy(alpha = 0.9f), look.accent, lit) else Color.White.copy(alpha = (0.3f + 0.5f * v) * shown)
                    drawLine(color, start, end, strokeWidth = (if (peak) 4f + 3f * lit else 3f).dp.toPx() * k, cap = StrokeCap.Round)
                }
                // The four quarters named round the outside.
                listOf("12 am" to 0, "6 am" to 6, "12 pm" to 12, "6 pm" to 18).forEach { (name, hour) ->
                    val angle = hour / 24f * 2f * PI.toFloat() - PI.toFloat() / 2f
                    val m = measurer.measure(name, labelStyle)
                    val reach = size.minDimension / 2f - maxOf(m.size.width, m.size.height) / 2f
                    val at = Offset(center.x + reach * cos(angle) - m.size.width / 2f, center.y + reach * sin(angle) - m.size.height / 2f)
                    drawText(m, topLeft = at, alpha = sweep)
                }
            }
            val name = hourName(s.clockHour)
            Text(name, style = type(fitted(name, FontWeight.SemiBold, side * 0.34f, cap = 60.sp * k), FontWeight.SemiBold), maxLines = 1, modifier = Modifier.rise(lit))
        }
    }
}

// ---- 5. Genres ---------------------------------------------------------------
