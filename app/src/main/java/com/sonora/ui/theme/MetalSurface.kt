package com.sonora.ui.theme

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** Motion tokens matching desktop Sonora `--ease` and machined detent springs. */
object MetalMotion {
    val Ease = CubicBezierEasing(0.22f, 1f, 0.36f, 1f)
    val SnappySpring = spring<Float>(dampingRatio = 0.78f, stiffness = 460f)
    val DetentSpring = spring<Float>(dampingRatio = 0.62f, stiffness = Spring.StiffnessMedium)
    const val TRACK_SWAP_MS = 260
}

/** Brushed-slate radial spotlight + subtle machined circular arcs matching desktop `--shell-bg` and `.metal-shell-arcs`. */
fun Modifier.metalCanvas(): Modifier = this.drawBehind {
    drawRect(SonoraColors.CanvasBg)
    val center = Offset(size.width * 0.56f, size.height * 0.10f)
    val radius = maxOf(size.width, size.height) * 0.85f
    drawRect(
        brush = Brush.radialGradient(
            0f to SonoraColors.SlateHighlight,
            0.48f to SonoraColors.SlateMid,
            1f to SonoraColors.SlateDeep,
            center = center,
            radius = radius,
        ),
    )
    // Sonora's signature layered circular brushed-silver machined arcs (ultra-subtle background motif).
    val outerR = size.width * 0.72f
    val outerC = Offset(size.width * 1.06f, size.height * 0.24f)
    drawCircle(
        brush = Brush.radialGradient(
            0f to Color.White.copy(alpha = 0.055f),
            0.62f to SonoraColors.Silver.copy(alpha = 0.02f),
            1f to Color.Transparent,
            center = Offset(outerC.x - outerR * 0.45f, outerC.y - outerR * 0.45f),
            radius = outerR * 1.35f,
        ),
        radius = outerR,
        center = outerC,
    )
    drawCircle(
        color = SonoraColors.AluminumLight.copy(alpha = 0.11f),
        radius = outerR,
        center = outerC,
        style = androidx.compose.ui.graphics.drawscope.Stroke(width = 1.dp.toPx()),
    )
    val innerR = size.width * 0.62f
    val innerC = Offset(size.width * 1.18f, size.height * 0.34f)
    drawCircle(
        color = SonoraColors.AluminumLight.copy(alpha = 0.08f),
        radius = innerR,
        center = innerC,
        style = androidx.compose.ui.graphics.drawscope.Stroke(width = 1.dp.toPx()),
    )
}

/** Shared 104-degree brushed-aluminium gradient brush matching desktop `--surface-brushed`. */
internal fun brushedAluminiumBrush(size: Size): Brush {
    val rad = (104.0 * PI / 180.0).toFloat()
    val dx = cos(rad)
    val dy = sin(rad)
    val half = maxOf(size.width, size.height) * 0.62f
    val c = Offset(size.width * 0.5f, size.height * 0.5f)
    return Brush.linearGradient(
        0f to SonoraColors.BrushedStop1,
        0.30f to SonoraColors.BrushedStop2,
        0.49f to SonoraColors.BrushedStop3,
        0.72f to SonoraColors.BrushedStop4,
        1f to SonoraColors.BrushedStop5,
        start = Offset(c.x - dx * half, c.y - dy * half),
        end = Offset(c.x + dx * half, c.y + dy * half),
    )
}

/** Shared machined vertical rim gradient for brushed-aluminium surfaces. */
internal fun brushedRimBrush(rimAlpha: Float = 0.58f): Brush = Brush.verticalGradient(
    0f to Color.White.copy(alpha = rimAlpha),
    0.55f to SonoraColors.AluminumBase.copy(alpha = rimAlpha * 0.45f),
    1f to Color.Black.copy(alpha = 0.22f),
)

/** Machined 104-degree brushed-aluminium gradient matching desktop `--surface-brushed`. */
fun Modifier.brushedAluminium(
    shape: Shape,
    rimAlpha: Float = 0.58f,
): Modifier = this
    .clip(shape)
    .drawBehind {
        drawRect(brush = brushedAluminiumBrush(size))
        // Subtle top-edge machined sheen.
        drawRect(
            brush = Brush.verticalGradient(
                0f to Color.White.copy(alpha = 0.32f),
                0.28f to Color.Transparent,
            ),
        )
    }
    .border(1.dp, brushedRimBrush(rimAlpha), shape)

/** Gunmetal surface matching desktop `--surface` / `--rail-bg` with satin hairline bevel. */
fun Modifier.gunmetalPanel(
    shape: Shape,
    raised: Boolean = false,
): Modifier {
    val top = if (raised) SonoraColors.RailTop else SonoraColors.GunmetalSurfaceTop
    val bot = if (raised) SonoraColors.RailBot else SonoraColors.GunmetalSurfaceBot
    val rimTop = Color.White.copy(alpha = if (raised) 0.24f else 0.16f)
    val rimBot = SonoraColors.AluminumBase.copy(alpha = if (raised) 0.18f else 0.12f)
    return this
        .clip(shape)
        .background(SonoraColors.GunmetalSolid.copy(alpha = if (raised) 0.90f else 0.86f), shape)
        .background(Brush.linearGradient(listOf(top, bot)), shape)
        .border(1.dp, Brush.verticalGradient(listOf(rimTop, rimBot)), shape)
}

/** Crisp satin bevel rim matching desktop card and artwork framing. */
fun Modifier.satinRim(
    shape: Shape,
    topAlpha: Float = 0.24f,
    midAlpha: Float = 0.12f,
    bottomAlpha: Float = 0.30f,
): Modifier = this.border(
    1.dp,
    Brush.verticalGradient(
        0f to Color.White.copy(alpha = topAlpha),
        0.5f to SonoraColors.AluminumBase.copy(alpha = midAlpha),
        1f to Color.Black.copy(alpha = bottomAlpha),
    ),
    shape,
)

/** Draw-phase prism hairline matching desktop `--prism-line` along the bottom edge. */
fun Modifier.prismProgressLine(
    progress: () -> Float,
    height: Dp = 2.dp,
    trackAlpha: Float = 0.14f,
): Modifier = this.drawWithContent {
    drawContent()
    val h = height.toPx()
    val y = size.height - h
    drawRect(
        color = SonoraColors.InkDark.copy(alpha = trackAlpha),
        topLeft = Offset(0f, y),
        size = Size(size.width, h),
    )
    val fillW = size.width * progress().coerceIn(0f, 1f)
    if (fillW > 0.5f) {
        drawRect(
            brush = Brush.horizontalGradient(
                0f to SonoraColors.PrismPink,
                0.42f to SonoraColors.PrismIndigo,
                0.82f to SonoraColors.PrismCyan,
                1f to SonoraColors.PrismWhite,
                startX = 0f,
                endX = size.width,
            ),
            topLeft = Offset(0f, y),
            size = Size(fillW, h),
        )
    }
}

/** Crisp machined press response shared across interactive metal rows and controls. */
@Composable
fun Modifier.metalPressScale(pressed: Boolean, targetScale: Float = 0.97f): Modifier {
    val scale by animateFloatAsState(
        targetValue = if (pressed) targetScale else 1f,
        animationSpec = MetalMotion.SnappySpring,
        label = "metalPressScale",
    )
    return this.graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}
