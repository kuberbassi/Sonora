package com.sonora.ui.player

import com.sonora.ui.theme.AppShapes

import androidx.compose.animation.togetherWith

import androidx.compose.foundation.layout.widthIn

import androidx.compose.foundation.border

import androidx.compose.ui.draw.shadow

import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import android.os.Build
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.width
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import com.sonora.ui.theme.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import com.sonora.ui.theme.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sonora.data.lyrics.LyricGap
import com.sonora.data.lyrics.LyricLine
import com.sonora.data.lyrics.LyricWord
import com.sonora.data.lyrics.Romanizer
import com.sonora.data.lyrics.instrumentalGaps
import com.sonora.data.lyrics.VOICE_SECOND
import com.sonora.data.lyrics.VOICE_TOGETHER
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import com.sonora.data.lyrics.Lyrics
import com.sonora.ui.LyricsState
import com.sonora.ui.components.MessageState
import com.sonora.ui.components.Placeholder
import com.sonora.ui.theme.LyricsTextStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.rememberTextMeasurer
import com.sonora.data.settings.LyricsAnimation
import androidx.compose.runtime.collectAsState
import com.sonora.data.settings.AppSettings
import com.sonora.data.settings.LyricsAlign
import kotlin.math.abs
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.first
import androidx.compose.runtime.snapshotFlow
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons

internal fun buildLyricRows(lines: List<LyricLine>): List<LyricRow> {
    val gaps = lines.instrumentalGaps().associateBy { it.afterIndex }
    return buildList {
        lines.forEachIndexed { i, line ->
            add(LyricRow.Line(i, line))
            gaps[i]?.let { add(LyricRow.Gap(it)) }
        }
    }
}

/**
 * Three dots for an instrumental break. They fill in one after another as the
 * break runs out, each easing in over its share of the break with a little
 * overlap, so the light runs along them evenly and you can see the next line
 * coming; meanwhile they breathe slowly (not with motion reduced).
 *
 * The row keeps its height whether the dots show or not, and they only fade:
 * a row growing and shrinking moved the lines under the scroll's own glide,
 * and the line after a break shook and settled instead of arriving smoothly.
 */
@Composable
internal fun GapDots(visible: Boolean, still: Boolean, progress: () -> Float) {
    val shown = animateFloatAsState(if (visible) 1f else 0f, tween(if (visible) 420 else 260), label = "gapShown")
    // The breathing runs only while the dots can be seen: every break's row in the list kept a
    // frame loop going for dots at zero opacity, and kept the screen redrawing while paused.
    val breathing by remember(still) { derivedStateOf { !still && shown.value > 0f } }
    val breath = if (breathing) {
        rememberInfiniteTransition(label = "gap").animateFloat(
            0.94f, 1.06f,
            infiniteRepeatable(tween(1_400, easing = androidx.compose.animation.core.FastOutSlowInEasing), RepeatMode.Reverse),
            label = "breath",
        )
    } else remember { androidx.compose.runtime.mutableFloatStateOf(1f) }
    val ink = MaterialTheme.colorScheme.onSurface
    Row(
        Modifier
            .padding(vertical = 18.dp)
            // Read while drawing only, so the breathing never recomposes the row.
            .graphicsLayer { scaleX = breath.value; scaleY = breath.value; alpha = shown.value; transformOrigin = TransformOrigin(0f, 0.5f) },
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        repeat(3) { i ->
            Box(
                Modifier
                    .size(14.dp)
                    .drawWithContent {
                        val lit = gapDotLit(progress(), i)
                        // A lit dot is a touch larger as well as brighter.
                        drawCircle(ink.copy(alpha = 0.28f + 0.72f * lit), radius = size.minDimension / 2 * (0.82f + 0.18f * lit))
                    },
            )
        }
    }
}

/**
 * How lit dot [i] of three is, [progress] (0 to 1) through a break: each eases in over
 * 40% of the break, overlapping the next, and the last is full just before the break ends.
 */
internal fun gapDotLit(progress: Float, i: Int): Float {
    val from = i * (0.98f - DOT_SPAN) / 2
    val x = ((progress - from) / DOT_SPAN).coerceIn(0f, 1f)
    return x * x * (3f - 2f * x)
}

private const val DOT_SPAN = 0.4f

/** How one [LyricsAnimation] treats lines: sizes, blur per line away, and glow. */
/** Empty room round a blurred line inside its blur's buffer, so the blur fades out before the buffer's edge. */
private val BLUR_BLEED = 28.dp

private class LineMotion(
    val activeScale: Float,
    val inactiveScale: Float,
    val blurPerLine: Float,
    val glow: Boolean,
    val inactiveAlpha: Float,
)

private fun motionOf(animation: LyricsAnimation) = when (animation) {
    LyricsAnimation.FLUID -> LineMotion(1f, 0.97f, 1.8f, glow = false, inactiveAlpha = 0.8f)
    LyricsAnimation.KARAOKE -> LineMotion(1f, 1f, 0f, glow = true, inactiveAlpha = 0.55f)
    // The active line stays at 1.0; the others shrink more, so it still reads as zoomed
    // without scaling the current line past its box, which chopped long lines.
    LyricsAnimation.ZOOM -> LineMotion(1f, 0.84f, 1.9f, glow = false, inactiveAlpha = 0.6f)
    LyricsAnimation.MINIMAL -> LineMotion(1f, 1f, 0f, glow = false, inactiveAlpha = 0.6f)
}

@Composable
internal fun LyricLineView(
    line: LyricLine,
    distance: Int,
    isActive: Boolean,
    animation: LyricsAnimation,
    blurEnabled: Boolean,
    position: () -> Long,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)? = null,
    romanized: String? = null,
    translated: String? = null,
    duet: Boolean = false,
    /** While lines are being picked to share: whether this one is. Null otherwise. */
    selected: Boolean? = null,
) {
    val motion = motionOf(animation)
    val bright = MaterialTheme.colorScheme.onSurface
    val picking = selected != null
    val minimal = animation == LyricsAnimation.MINIMAL
    // Springs rather than timed curves: a line change that comes before the last has
    // settled carries on from where, and how fast, everything was going.
    val settle: androidx.compose.animation.core.AnimationSpec<Float> =
        if (minimal) tween(200) else spring(dampingRatio = 1f, stiffness = LINE_STIFFNESS)
    // How far this line is into being the sung one, 0 to 1. Its brightness, its sub-lines,
    // its glow and its sweep all follow it, so none of them switches in one frame.
    val activation = animateFloatAsState(if (isActive && !picking) 1f else 0f, settle, label = "lineLit")
    val scale by animateFloatAsState(if (isActive || picking) motion.activeScale else motion.inactiveScale, settle, label = "lineScale")
    // The words are always drawn in the bright colour and dimmed here, so becoming the
    // sung line is one continuous fade rather than a colour swapped in one frame.
    val alpha by animateFloatAsState(
        when {
            picking -> (if (selected == true) 1f else 0.6f) * DIM
            isActive -> 1f
            else -> (motion.inactiveAlpha - 0.06f * (minOf(abs(distance), 5) - 1) - if (distance < 0) 0.1f else 0f).coerceAtLeast(0.18f) * DIM
        },
        settle,
        label = "lineAlpha",
    )
    // Read only while drawing (below), and in whole pixels. Only the lines either side of
    // the change (the one lighting and the one leaving) ease theirs; the rest step once
    // per line change. Easing every line's blur re-blurred each of them on every frame of
    // every change, which is what made the page stutter before.
    val blurTarget = if (!blurEnabled || isActive || picking) 0f else minOf(abs(distance), 6) * motion.blurPerLine
    val blur = animateFloatAsState(
        blurTarget,
        if (abs(distance) <= 1 && !minimal) spring(dampingRatio = 1f, stiffness = LINE_STIFFNESS) else androidx.compose.animation.core.snap(),
        label = "lineBlur",
    )
    val blurCache = remember { BlurCache() }
    // Picking lines, each sits on its own card, the picked ones a shade lighter.
    val card by androidx.compose.animation.animateColorAsState(
        when (selected) {
            null -> Color.Transparent
            true -> bright.copy(alpha = 0.16f)
            false -> bright.copy(alpha = 0.06f)
        },
        tween(220),
        label = "lineCard",
    )
    val ui by AppSettings.ui.collectAsState()
    val centred = ui.lyricsAlign == LyricsAlign.CENTER
    // In a duet the second voice's lines sit on the right and lines sung together in the middle.
    val align = when {
        !duet || centred -> if (centred) TextAlign.Center else TextAlign.Start
        line.voice == VOICE_SECOND -> TextAlign.End
        line.voice == VOICE_TOGETHER -> TextAlign.Center
        else -> TextAlign.Start
    }
    // A right-to-left line starts at the right: Start and End swap sides, and it sweeps leftwards.
    val rtl = remember(line) { com.sonora.data.lyrics.readsRightToLeft(line) }
    val origin = when (align) { TextAlign.Center -> 0.5f; TextAlign.End -> if (rtl) 0f else 1f; else -> if (rtl) 1f else 0f }
    val base = lyricsStyle().copy(textAlign = align, textDirection = if (rtl) TextDirection.Rtl else TextDirection.Ltr)
        .let { if (tightTrackingFits(line.text)) it else it.copy(letterSpacing = 0.sp) }
    val glow = motion.glow || ui.lyricsGlow
    val text = remember(line) { if (line.words.isEmpty()) line.text else line.words.joinToString("") { it.text } }
    // Words light one by one only where the source timed them. A line timed as a whole
    // isn't swept on guessed word times: a soft wash crosses it once as it lights.
    val wash = !minimal
    val swept = (line.wordSynced && line.words.isNotEmpty()) || wash
    val cardPad by animateDpAsState(if (picking) 14.dp else 0.dp, tween(220), label = "cardPad")
    Column(
        Modifier
            .fillMaxWidth()
            .padding(vertical = cardPad / 5)
            // The card is drawn in its shape, not clipped to it: a clip would cut a
            // blurred line's soft edge into a hard box.
            .background(card, MaterialTheme.shapes.medium)
            .combinedClickable(remember { MutableInteractionSource() }, indication = com.sonora.ui.components.FocusRing(MaterialTheme.shapes.medium), onLongClick = onLongClick, onClick = onClick)
            .padding(vertical = 10.dp, horizontal = cardPad)
            // The fade and the size sit outside the blur. Inside it, each frame of a line
            // change's fade changed the blurred layer's content, so every visible line was
            // blurred again on every frame of every line change. Outside, the blurred
            // picture is kept and only scaled and faded, which costs next to nothing. The
            // fade is still applied to what's drawn (ModulateAlpha), with no buffer of its
            // own to clip the blur's edge.
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
                this.alpha = alpha
                compositingStrategy = CompositingStrategy.ModulateAlpha
                transformOrigin = TransformOrigin(origin, 0.5f)
            }
            // Android blurs a layer inside a buffer its own size, so whatever the
            // blur would spread past the line was cut off in a hard box. The
            // blurred layer is made BLUR_BLEED larger on every side, with that
            // much empty space round the words, and laid out as if it weren't:
            // the line takes the same room and wraps the same, and its blur fades
            // to nothing inside the buffer.
            .then(
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && blurEnabled) {
                    Modifier
                        .layout { measurable, constraints ->
                            val bleed = BLUR_BLEED.roundToPx()
                            val grown = constraints.copy(
                                minWidth = constraints.minWidth + bleed * 2,
                                maxWidth = if (constraints.hasBoundedWidth) constraints.maxWidth + bleed * 2 else constraints.maxWidth,
                                minHeight = constraints.minHeight + bleed * 2,
                                maxHeight = if (constraints.hasBoundedHeight) constraints.maxHeight + bleed * 2 else constraints.maxHeight,
                            )
                            val p = measurable.measure(grown)
                            layout((p.width - bleed * 2).coerceAtLeast(0), (p.height - bleed * 2).coerceAtLeast(0)) { p.place(-bleed, -bleed) }
                        }
                        .graphicsLayer {
                            // Whole pixels, and the same effect object while the radius holds:
                            // a new one each frame would re-blur for nothing a viewer could see.
                            renderEffect = blurCache.effect(kotlin.math.round(blur.value.dp.toPx()))
                            clip = false
                        }
                        .padding(BLUR_BLEED)
                } else Modifier,
            ),
    ) {
        LineText(text, line, base, bright, rtl, swept, wash, glow, activation, position)
        // Backing vocals, smaller and softer, under the line they're sung with. They
        // brighten and dim with it, on the same curve.
        line.background?.let {
            Text(
                it,
                style = base.copy(fontSize = base.fontSize * 0.62f, lineHeight = base.lineHeight * 0.62f),
                color = bright,
                modifier = Modifier.fillMaxWidth().padding(top = 2.dp).graphicsLayer { this.alpha = lerp(0.25f, 0.6f, activation.value) },
            )
        }
        romanized?.let {
            Text(
                it,
                style = base.copy(fontSize = base.fontSize * 0.5f, lineHeight = base.lineHeight * 0.55f, fontWeight = androidx.compose.ui.text.font.FontWeight.Medium),
                color = bright,
                modifier = Modifier.fillMaxWidth().padding(top = 4.dp).graphicsLayer { this.alpha = lerp(0.3f, 0.75f, activation.value) },
            )
        }
        translated?.let {
            Text(
                it,
                // The translation reads in its own direction (an Urdu one under an English line
                // runs right to left) but keeps to the line's side, and only Latin, Greek and
                // Cyrillic keep the lyrics' tight tracking, scaled with the smaller size.
                style = base.copy(
                    fontSize = base.fontSize * 0.55f,
                    lineHeight = base.lineHeight * 0.6f,
                    letterSpacing = if (tightTrackingFits(it)) LyricsTextStyle.letterSpacing * 0.55f else 0.sp,
                    textDirection = TextDirection.Content,
                    textAlign = when (align) {
                        TextAlign.Center -> TextAlign.Center
                        TextAlign.End -> if (rtl) TextAlign.Left else TextAlign.Right
                        else -> if (rtl) TextAlign.Right else TextAlign.Left
                    },
                ),
                color = bright,
                modifier = Modifier.fillMaxWidth().padding(top = 3.dp).graphicsLayer { this.alpha = lerp(0.4f, 0.85f, activation.value) },
            )
        }
    }
}

private fun lerp(from: Float, to: Float, t: Float) = from + (to - from) * t

/** One line's blur effect, made again only when its whole-pixel radius changes. */
private class BlurCache {
    private var radius = 0f
    private var effect: androidx.compose.ui.graphics.RenderEffect? = null

    fun effect(px: Float): androidx.compose.ui.graphics.RenderEffect? {
        if (px < 1f) return null
        if (px != radius || effect == null) {
            radius = px
            effect = androidx.compose.ui.graphics.BlurEffect(px, px, androidx.compose.ui.graphics.TileMode.Decal)
        }
        return effect
    }
}

/**
 * A line's own words, with the sweep drawn over them while it's lit. One text node and
 * one layout through activation (replacing the node made the first lit frame draw
 * without its sweep, then flash). The glow is the only thing here that changes with
 * [activation] in composition, and only where it's on, in a few steps.
 */
@Composable
private fun LineText(
    text: String,
    line: LyricLine,
    base: androidx.compose.ui.text.TextStyle,
    bright: Color,
    rtl: Boolean,
    swept: Boolean,
    wash: Boolean,
    glow: Boolean,
    activation: androidx.compose.runtime.State<Float>,
    position: () -> Long,
) {
    val layout = remember(text) { mutableStateOf<TextLayoutResult?>(null) }
    val style = if (glow) {
        val level by remember { derivedStateOf { kotlin.math.round(activation.value * GLOW_STEPS) / GLOW_STEPS } }
        if (level > 0f) base.copy(shadow = Shadow(bright.copy(alpha = 0.55f * level), blurRadius = 24f)) else base
    } else base
    Text(
        text = text,
        style = style,
        color = bright,
        onTextLayout = { layout.value = it },
        modifier = Modifier.fillMaxWidth()
            // The sung line's glow spreads past its words, and the buffer the sweep is drawn in
            // is only as big as the text: the glow stopped at its edge in a dark line. The
            // buffer is GLOW_BLEED larger on every side, laid out as if it weren't.
            .layout { measurable, constraints ->
                val bleed = GLOW_BLEED.roundToPx()
                val p = measurable.measure(constraints.copy(
                    minWidth = constraints.minWidth + bleed * 2,
                    maxWidth = if (constraints.hasBoundedWidth) constraints.maxWidth + bleed * 2 else constraints.maxWidth,
                    minHeight = constraints.minHeight + bleed * 2,
                    maxHeight = if (constraints.hasBoundedHeight) constraints.maxHeight + bleed * 2 else constraints.maxHeight,
                ))
                layout((p.width - bleed * 2).coerceAtLeast(0), (p.height - bleed * 2).coerceAtLeast(0)) { p.place(-bleed, -bleed) }
            }
            // Only a line being swept needs a buffer of its own, for the sweep to dim its
            // words and nothing behind them; every other line draws straight through.
            .graphicsLayer { compositingStrategy = if (swept && activation.value > 0f) CompositingStrategy.Offscreen else CompositingStrategy.Auto }
            .padding(GLOW_BLEED)
            .drawWithCache {
                // Worked out once per layout: where the rows and words sit, the front's path
                // through the line, and a brush per row. Per frame, only drawing.
                val sweep = layout.value?.takeIf { swept }?.let { lineSweep(it, line, text, rtl, base.fontSize.toPx(), wash, GLOW_BLEED.toPx()) }
                onDrawWithContent {
                    drawContent()
                    if (sweep == null) return@onDrawWithContent
                    // The clock is read only while the line is lit, so no other line redraws as it runs.
                    val strength = activation.value * SWEEP_DIM
                    if (strength > 0.001f) sweep.painter.draw(this, sweep.timeline.frontAt(position().toDouble()), strength)
                }
            }
            // The words (and the glow) recorded once in a layer of their own: the sweep above
            // redraws every frame, and without this the text and its blurred glow were laid
            // down again with it each time.
            .graphicsLayer(),
    )
}

/** A line's sweep: where its rows and words sit, the front's path through them, and the brushes to draw it. */
private class LineSweep(val painter: SweepPainter, val timeline: SweepTimeline, val strip: SweepLayout)

/**
 * The sweep for [line] as [layout] lays it out: word by word where the source timed
 * the words, a wash where it timed only the line (if [wash]), none otherwise.
 */
private fun lineSweep(layout: TextLayoutResult, line: LyricLine, text: String, rtl: Boolean, fontPx: Float, wash: Boolean, pad: Float): LineSweep? {
    val strip = SweepLayout.of(layout, line, text, rtl)
    if (strip.rows == 0) return null
    return if (line.wordSynced && line.words.isNotEmpty()) {
        val feather = fontPx * WORD_FEATHER_EM
        LineSweep(SweepPainter(strip, feather, pad, pad), SweepTimeline.words(line, strip, feather), strip)
    } else if (wash) {
        val feather = maxOf(fontPx * WASH_FEATHER_EM, strip.total * 0.3f)
        LineSweep(SweepPainter(strip, feather, pad, pad), SweepTimeline.wash(line.startMs - LINE_LEAD_MS, strip, feather), strip)
    } else null
}

/** How much the part of the sung line not reached yet is held back: it shows at 60%. */
private const val SWEEP_DIM = 0.4f
/** The wash over a line-timed line is this many em wide, or a third of the line if that's more. */
private const val WASH_FEATHER_EM = 3f
/** Lines that aren't the sung one are drawn at this share of the colour, before their own fade by distance. */
private const val DIM = 0.45f
/** The glow comes and goes in this many steps, each a recomposition of the line's text only. */
private const val GLOW_STEPS = 12f
/** How briskly a line brightens, dims, grows and shrinks: critically damped, about 0.45 s. */
private const val LINE_STIFFNESS = 150f

/**
 * Whether [text] can take the lyrics' tight tracking: only when its letters are Latin, Greek
 * or Cyrillic. Arabic and Urdu letters join each other and have narrow spaces, so negative
 * letter spacing pulls the joins apart and closes the gaps between words; Indic vowel signs
 * and other scripts suffer the same. Those are drawn with the font's own spacing.
 */
internal fun tightTrackingFits(text: String): Boolean = text.all { c ->
    !c.isLetter() || when (Character.UnicodeScript.of(c.code)) {
        Character.UnicodeScript.LATIN, Character.UnicodeScript.GREEK, Character.UnicodeScript.CYRILLIC, Character.UnicodeScript.COMMON -> true
        else -> false
    }
}

/** Room round a line's words for its glow to fade out in (the glow's blur is 24 px). */
private val GLOW_BLEED = 16.dp

/**
 * Where the sweep has got to, for a caller that follows it: the front's x in
 * the text's own coordinates. Written from the draw, so reading it costs
 * nothing and needs no state.
 */
internal class SungLineProbe {
    var headX = 0f

    /** Where the front will be one lead from now, in the same coordinates: a follower that aims here keeps no trail behind a moving front. */
    var headAheadX = 0f
}

/**
 * One line lit as it's sung, for the player's one-line preview: swept word by word
 * with the same feathered edge as the lyrics page where the source timed the words,
 * lit whole where it only timed lines.
 */
@Composable
internal fun SungLine(line: LyricLine, position: () -> Long, style: androidx.compose.ui.text.TextStyle, modifier: Modifier = Modifier, probe: SungLineProbe? = null, probeLeadMs: Long = 0L) {
    val bright = MaterialTheme.colorScheme.onSurface
    val text = remember(line) { if (line.words.isEmpty()) line.text else line.words.joinToString("") { it.text } }
    val layout = remember(text) { mutableStateOf<TextLayoutResult?>(null) }
    val rtl = remember(line) { com.sonora.data.lyrics.readsRightToLeft(line) }
    Text(
        text,
        style = style.copy(textDirection = if (rtl) TextDirection.Rtl else TextDirection.Ltr)
            .let { if (tightTrackingFits(line.text)) it else it.copy(letterSpacing = 0.sp) },
        color = bright,
        maxLines = 1,
        overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
        onTextLayout = { layout.value = it },
        modifier = modifier
            .graphicsLayer { compositingStrategy = if (line.wordSynced) CompositingStrategy.Offscreen else CompositingStrategy.Auto }
            .drawWithCache {
                val sweep = layout.value?.takeIf { line.wordSynced }?.let { lineSweep(it, line, text, rtl, style.fontSize.toPx(), wash = false, pad = 0f) }
                onDrawWithContent {
                    drawContent()
                    if (sweep != null) {
                        val now = position()
                        val front = sweep.timeline.frontAt(now.toDouble())
                        // The preview is a single row, so the front's place on
                        // the strip is its x in the text.
                        if (probe != null) {
                            probe.headX = sweep.strip.xOn(0, front)
                            probe.headAheadX = if (probeLeadMs > 0L) {
                                sweep.strip.xOn(0, sweep.timeline.frontAt((now + probeLeadMs).toDouble()))
                            } else {
                                probe.headX
                            }
                        }
                        sweep.painter.draw(this, front, 0.55f)
                    }
                }
            }
            // The words in a layer of their own, so the sweep's per-frame redraw doesn't lay them down again.
            .graphicsLayer(),
    )
}

/** While the sources are asked: a small pill saying the lyrics are on their way, with a turning mark. */
@Composable
internal fun SettingUpBadge(modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    Row(
        modifier
            .clip(CircleShape)
            .background(colors.onSurface.copy(alpha = 0.10f))
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        androidx.compose.material3.CircularProgressIndicator(
            Modifier.size(12.dp), color = colors.onSurface, strokeWidth = 1.5.dp, trackColor = colors.onSurface.copy(alpha = 0.2f),
        )
        androidx.compose.foundation.layout.Spacer(Modifier.size(8.dp))
        Text("Setting up the lyrics…", style = MaterialTheme.typography.labelLarge, color = colors.onSurface.copy(alpha = 0.85f))
    }
}

/** Three dots breathing in sequence while an intro plays; like [GapDots], they fade but keep their room. */
@Composable
internal fun IntroDots(visible: Boolean, still: Boolean) {
    val shown = animateFloatAsState(if (visible) 1f else 0f, tween(if (visible) 420 else 260), label = "introShown")
    // Pulsing only while they can be seen; the intro row stays in the list after the singing starts.
    val pulsing by remember(still) { derivedStateOf { !still && shown.value > 0f } }
    Row(Modifier.padding(vertical = 18.dp).graphicsLayer { alpha = shown.value }, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        val transition = if (pulsing) rememberInfiniteTransition(label = "intro") else null
        repeat(3) { i ->
            val s = transition?.animateFloat(
                0.6f,
                1f,
                infiniteRepeatable(tween(600, delayMillis = i * 200), RepeatMode.Reverse),
                label = "dot",
            ) ?: remember { androidx.compose.runtime.mutableFloatStateOf(1f) }
            Box(
                Modifier
                    .size(14.dp)
                    .graphicsLayer { scaleX = s.value; scaleY = s.value; alpha = s.value }
                    .clip(CircleShape)
                    .background(MaterialTheme.colorScheme.onSurface),
            )
        }
    }
}

@Composable
internal fun Credit(source: String) {
    Spacer(Modifier.height(24.dp))
    Text(
        com.sonora.i18n.Tr.f("Lyrics from {0}", source),
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Text(
        "Long-press a line to share it on a card. Out of time? Pick the line being sung and tap sync.",
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
        modifier = Modifier.padding(top = 4.dp),
    )
}

internal const val RESUME_FOLLOW_MS = 3_000L
/** Where the current line sits, as a share of the height from the top: room for one line above it. */
/** Where the active line sits, down from the top: high, with only a sliver of the line before it showing. */
internal const val LINE_ANCHOR = 0.085f
/** How far ahead of its timestamp a line lights up. */
internal const val LINE_LEAD_MS = 150L

/** The lyrics style at the size and alignment chosen in Settings. */
@Composable
internal fun lyricsStyle(): androidx.compose.ui.text.TextStyle {
    val ui = AppSettings.ui.collectAsState().value
    val scale = ui.lyricsTextScale
    return LyricsTextStyle.copy(
        fontFamily = MaterialTheme.typography.bodyLarge.fontFamily,
        fontSize = LyricsTextStyle.fontSize * scale,
        lineHeight = LyricsTextStyle.lineHeight * scale,
        textAlign = if (ui.lyricsAlign == LyricsAlign.CENTER) TextAlign.Center else TextAlign.Start,
    )
}
