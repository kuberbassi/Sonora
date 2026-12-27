package com.sonora.ui.components

import androidx.compose.animation.core.Easing
import androidx.compose.runtime.withFrameNanos
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import android.graphics.drawable.AdaptiveIconDrawable
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntSize
import kotlin.math.exp
import kotlin.math.ln
import kotlinx.coroutines.delay

/** Plays once per launch of the app, not each time the screen is rebuilt. */
object Opening {
    var played = false
}

/** The splash's black, which the system splash screen and the icon use too. */
val OPENING_FIELD = Color.Black

/**
 * The opening: the launcher icon that's chosen (Settings › App icon) takes over from the system
 * splash at the same size, settles with a glint of light across it, then the screen dives into
 * it: its mark turns into a window onto the app, outlined in the mark's own colour, and rushes
 * toward you until the app fills the screen, as if flying through the logo. The app behind the
 * window never moves: it is simply revealed. [onDive] reports the dive, 0 to 1,
 * so the app behind can come forward as it's revealed. Its motion is driven by the drawn frames
 * themselves, using elapsed time so a slow frame does not extend the opening.
 * [onDone] removes this. [icon] is the chosen icon unless one is given.
 */
@Composable
internal fun OpeningReveal(onDive: (Float) -> Unit, onDone: () -> Unit, icon: com.sonora.ui.settings.AppIcon? = null) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val mark = remember {
        // The adaptive launcher foreground is scaled to 80% around its center.
        // Use the same geometry for the shine, cutout and outline.
        markPath().apply {
            asAndroidPath().transform(android.graphics.Matrix().apply {
                setScale(0.8f, 0.8f, MARK_VIEWPORT / 2f, MARK_VIEWPORT / 2f)
            })
        }
    }
    val disc = remember { Path().apply { addOval(Rect(Offset(MARK_VIEWPORT / 2f, MARK_VIEWPORT / 2f), DISC_RADIUS)) } }
    val look = remember(icon) {
        val chosen = icon ?: runCatching { com.sonora.ui.settings.AppIcon.selected(context) }.getOrDefault(com.sonora.ui.settings.AppIcon.Classic)
        runCatching { openingLook(context, chosen, with(density) { 240.dp.roundToPx() }) }.getOrNull()
    }
    val settle = remember { mutableFloatStateOf(0f) }
    val dive = remember { mutableFloatStateOf(0f) }
    val done by rememberUpdatedState(onDone)
    val report by rememberUpdatedState(onDive)
    LaunchedEffect(Unit) {
        awaitReadyFrames()
        runPhase(SETTLE_MS, CubicBezierEasing(0.2f, 0f, 0f, 1f)) { settle.floatValue = it }
        delay(HOLD_MS)
        // Through the mark the camera gathers speed.
        runPhase(DIVE_MS, CubicBezierEasing(0.6f, 0f, 0.85f, 0.35f)) {
            dive.floatValue = it
            report(it)
        }
        report(1f)
        done()
    }
    Canvas(
        Modifier
            .fillMaxSize()
            // Its own layer, so the window cut through it shows the app below.
            .graphicsLayer {
                compositingStrategy = if (dive.floatValue > 0.04f) CompositingStrategy.Offscreen
                    else CompositingStrategy.Auto
            },
    ) {
        val d = dive.floatValue
        val st = settle.floatValue
        // The system splash draws the 108-unit icon 240dp across; start exactly there.
        val base = 240.dp.toPx() / MARK_VIEWPORT
        // The icon grows a touch as it settles and never comes back: the dive continues straight
        // from that size, so the whole opening is one motion with no false start in it.
        val breathe = 1f + 0.05f * st
        val s = base * breathe * exp(ln(ZOOM) * d * d)
        val window = smooth(0.04f, 0.28f, d)
        val fade = 1f - smooth(0.8f, 1f, d)
        // A wave icon's coloured disc gives way to the black field as the mark opens, so a light
        // icon (Pearl) doesn't fill the screen around the window as it grows.
        val discFade = 1f - smooth(0.2f, 0.6f, d)
        // The edge is in the mark's colour against its disc, and turns white as the disc gives way to black.
        val rimColor = androidx.compose.ui.graphics.lerp(Color.White, look?.rim ?: Color.White, discFade)

        drawRect(OPENING_FIELD, alpha = fade)
        // An edge that stays the same width on screen however big the icon gets.
        val rim = Stroke(width = RIM.toPx() / s, join = StrokeJoin.Round)
        translate(center.x - MARK_VIEWPORT / 2f * s, center.y - MARK_VIEWPORT / 2f * s) {
            scale(s, s, pivot = Offset.Zero) {
                val full = IntSize(MARK_VIEWPORT.toInt(), MARK_VIEWPORT.toInt())
                // The icon's background, round as the splash shows it.
                look?.background?.let { bg ->
                    clipPath(disc) { drawImage(bg, dstSize = full, alpha = discFade, filterQuality = FilterQuality.Medium) }
                }
                // The mark, in the icon's own colours (white on the classic black).
                val fg = look?.foreground
                if (fg != null) drawImage(fg, dstSize = full, alpha = 1f - window, filterQuality = FilterQuality.Medium)
                else drawPath(mark, Color.White, alpha = 1f - window)
                // A band of light that runs across the icon once as it settles.
                if (st in 0.05f..0.98f && d == 0f) {
                    val x = -30f + 170f * st
                    drawPath(
                        mark,
                        Brush.linearGradient(
                            listOf(com.sonora.ui.theme.SonoraColors.ShimmerClear, com.sonora.ui.theme.SonoraColors.ShimmerPeak, com.sonora.ui.theme.SonoraColors.ShimmerClear),
                            start = Offset(x - 18f, 30f),
                            end = Offset(x + 18f, 78f),
                        ),
                        blendMode = BlendMode.SrcAtop,
                    )
                }
                // Then the mark becomes a window onto the app.
                if (window > 0f) drawPath(mark, Color.Black, alpha = window, blendMode = BlendMode.DstOut)
                // Its edge outlines the window, so the way in shows even when the app behind is as
                // dark as the field around it.
                if (window > 0f && fade > 0f) drawPath(mark, rimColor, alpha = fade * window, style = rim)
            }
        }
    }
}

/** The chosen icon as the opening draws it: its layers at the splash's size, and the colour of its edge. */
private class OpeningLook(
    val background: ImageBitmap?,
    val foreground: ImageBitmap?,
    val rim: Color,
)

private fun openingLook(context: android.content.Context, icon: com.sonora.ui.settings.AppIcon, px: Int): OpeningLook? {
    val adaptive = context.resources.getDrawable(icon.resource, context.theme) as? AdaptiveIconDrawable ?: return null
    fun layer(d: android.graphics.drawable.Drawable?): android.graphics.Bitmap? {
        if (d == null) return null
        val bitmap = android.graphics.Bitmap.createBitmap(px, px, android.graphics.Bitmap.Config.ARGB_8888)
        d.setBounds(0, 0, px, px)
        d.draw(android.graphics.Canvas(bitmap))
        return bitmap
    }
    val background = layer(adaptive.background)
    val foreground = layer(adaptive.foreground)
    // The edge takes the mark's colour (dark on Pearl, gold on Gold).
    val rim = foreground?.let(::averageInk) ?: Color.White
    return OpeningLook(background?.asImageBitmap(), foreground?.asImageBitmap(), rim)
}

/** The average colour of the solid pixels in [bitmap], sampled on a grid. */
private fun averageInk(bitmap: android.graphics.Bitmap): Color? {
    var r = 0L; var g = 0L; var b = 0L; var n = 0
    val step = (bitmap.width / 48).coerceAtLeast(1)
    for (y in 0 until bitmap.height step step) for (x in 0 until bitmap.width step step) {
        val p = bitmap.getPixel(x, y)
        if (android.graphics.Color.alpha(p) < 200) continue
        r += android.graphics.Color.red(p); g += android.graphics.Color.green(p); b += android.graphics.Color.blue(p); n++
    }
    return if (n == 0) null else Color((r / n).toInt(), (g / n).toInt(), (b / n).toInt())
}

/** Let the first screen settle before starting the motion, with a bounded wait. */
private suspend fun awaitReadyFrames() {
    val start = withFrameNanos { it }
    var last = start
    var steady = 0
    while (steady < 2) {
        val now = withFrameNanos { it }
        steady = if (now - last <= 25_000_000L) steady + 1 else 0
        if (now - start >= 150_000_000L) break
        last = now
    }
}

/** Advance by elapsed frame time without a per-frame Animatable mutation. */
private suspend fun runPhase(ms: Int, easing: Easing, onProgress: (Float) -> Unit) {
    val start = withFrameNanos { it }
    var progress = 0f
    while (progress < 1f) {
        val now = withFrameNanos { it }
        progress = ((now - start).toFloat() / (ms * 1_000_000f)).coerceIn(0f, 1f)
        onProgress(easing.transform(progress))
    }
}

private fun smooth(from: Float, to: Float, x: Float): Float {
    val t = ((x - from) / (to - from)).coerceIn(0f, 1f)
    return t * t * (3f - 2f * t)
}

/** The width of the white edge around the mark. */
private val RIM = 2.5.dp
private const val SETTLE_MS = 300
private const val HOLD_MS = 40L
private const val DIVE_MS = 600
/** How many times its size the mark grows to by the end of the dive, enough for its band to fill the screen. */
private const val ZOOM = 90f
/** The splash's round mask: 160dp of the 240dp icon, in [MARK_VIEWPORT] units. */
private const val DISC_RADIUS = 36f
