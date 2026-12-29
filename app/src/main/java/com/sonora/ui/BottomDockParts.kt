package com.sonora.ui

import com.sonora.ui.components.tipAnchor
import androidx.compose.animation.core.tween
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.animation.Crossfade
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.withFrameNanos
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.math.roundToInt
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.ui.zIndex
import androidx.compose.ui.layout.layout
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.border
import androidx.compose.ui.draw.shadow
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.runtime.collectAsState
import com.sonora.data.settings.AppSettings
import com.sonora.data.settings.GlassStyle
import com.sonora.ui.components.LocalBackdrop
import com.sonora.ui.components.lensSource
import com.sonora.ui.components.raisedLens
import com.sonora.ui.components.liquidGlassOn
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.SpringSpec
import androidx.compose.animation.core.spring
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import com.sonora.ui.theme.Icon
import androidx.compose.material3.MaterialTheme
import com.sonora.ui.theme.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.Constraints
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.sizeIn
import com.sonora.data.settings.DockLens
import com.sonora.data.settings.DockMotion
import com.sonora.ui.components.glass
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons

/** One destination: the icon, filled and lifted a little when open, over its name. */
@Composable
internal fun DockItem(
    tab: ChromeTab,
    selected: Boolean,
    modifier: Modifier,
    collapse: () -> Float = { 0f },
    roomy: Boolean = false,
    onClick: () -> Unit
) {
    val interaction = remember { MutableInteractionSource() }
    val expressive = com.sonora.ui.theme.expressiveLook()
    val scale by animateFloatAsState(
        if (selected) (if (expressive) 1.12f else 1.06f) else 1f,
        // The Material look's pick bounces, as Expressive's motion does.
        if (expressive) spring(dampingRatio = 0.45f, stiffness = 420f) else spring(dampingRatio = 0.85f, stiffness = 320f),
        label = "dockScale",
    )
    val ink = dockInk()
    val fg by animateColorAsState(
        if (selected) ink.on else ink.off,
        tween(320, easing = FastOutSlowInEasing),
        label = "dockFg",
    )
    Column(
        modifier
            .clip(LENS_SHAPE)
            .clickable(
                interactionSource = interaction,
                indication = com.sonora.ui.components.FocusRing(LENS_SHAPE),
                onClick = onClick
            )
            .semantics { role = Role.Tab; this.selected = selected },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Crossfade(
            selected,
            animationSpec = tween(280, easing = FastOutSlowInEasing),
            label = "dockIcon"
        ) { on ->
            Icon(
                if (on) tab.selectedIcon else tab.icon,
                null,
                tint = fg,
                // With fewer tabs each has more room, and uses it.
                modifier = Modifier
                    .size(if (roomy) 29.dp else 25.dp)
                    .graphicsLayer {
                        // Folding into a button, the icon drops to the middle as the name goes.
                        val c = collapse()
                        val s = scale * (1f + 0.04f * c)
                        scaleX = s
                        scaleY = s
                        translationY = 9.dp.toPx() * c
                    },
            )
        }
        Text(
            com.sonora.ui.theme.tr(tab.label),
            style = (if (roomy) MaterialTheme.typography.labelMedium else MaterialTheme.typography.labelSmall).let {
                if (ink.shade != null) it.copy(
                    shadow = ink.shade
                ) else it
            },
            // One weight either way, so the name doesn't change width as it's picked.
            fontWeight = FontWeight.SemiBold,
            color = fg,
            maxLines = 1,
            modifier = Modifier
                .padding(top = 2.dp)
                .graphicsLayer {
                    val c = collapse()
                    alpha = (1f - c * 2.5f).coerceIn(0f, 1f)
                    translationY = 6.dp.toPx() * c
                },
        )
    }
}

/** Search on its own: a glass circle that fills with the accent while search is open. */
@Composable
internal fun SearchOrb(selected: Boolean, modifier: Modifier = Modifier, onLongPress: (() -> Unit)? = null, onClick: () -> Unit) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val scale by animateFloatAsState(
        if (pressed) 0.9f else 1f,
        spring(dampingRatio = 0.5f, stiffness = 600f),
        label = "orbScale"
    )
    val fill by animateColorAsState(
        if (selected) MaterialTheme.colorScheme.primary else Color.Transparent,
        spring(stiffness = 500f),
        label = "orbFill"
    )
    // Holding Search listens for the song playing nearby; pointed out once, from the second launch.
    val recognizeTip = com.sonora.ui.components.rememberTipTarget(
        com.sonora.data.tips.Tip.RECOGNIZE,
        "Press and hold Search to find out what's playing around you.",
        enabled = onLongPress != null,
    )
    val ink = dockInk()
    val fg by animateColorAsState(
        if (selected) MaterialTheme.colorScheme.onPrimary else ink.search,
        label = "orbFg"
    )
    Box(
        modifier
            .sizeIn(maxWidth = CHROME_TAB_HEIGHT, maxHeight = CHROME_TAB_HEIGHT)
            .aspectRatio(1f)
            .tipAnchor(recognizeTip)
            .graphicsLayer { scaleX = scale; scaleY = scale }
            .dockShadow(CircleShape, soft = com.sonora.ui.theme.expressiveLook())
            .glass(CircleShape, tint = ink.film ?: MaterialTheme.colorScheme.surfaceContainerHigh, matteChrome = false)
            .dockHighlight(CircleShape)
            .padding(DOCK_INSET)
            .clip(CircleShape)
            .background(fill)
            .combinedClickable(
                interactionSource = interaction,
                indication = com.sonora.ui.components.FocusRing(CircleShape),
                onClick = onClick,
                onLongClick = onLongPress?.let { long ->
                    { com.sonora.data.tips.Tips.done(com.sonora.data.tips.Tip.RECOGNIZE); long() }
                }
            )
            .semantics { role = Role.Tab; this.selected = selected },
        contentAlignment = Alignment.Center,
    ) {
        Icon(ImageVector.vectorResource(AppIcons.Search), "Search", tint = fg, modifier = Modifier.size(26.dp))
    }
}

/**
 * The open tab on its own, for [DockMotion.SINK] with nothing playing: its
 * filled icon in the accent colour inside a glass circle. Tapping it brings
 * the whole dock back.
 */
@Composable
internal fun TabOrb(
    tab: ChromeTab,
    searchSelected: Boolean,
    modifier: Modifier,
    onClick: () -> Unit
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val scale by animateFloatAsState(
        if (pressed) 0.9f else 1f,
        spring(dampingRatio = 0.5f, stiffness = 600f),
        label = "tabOrbScale"
    )
    val ink = dockInk()
    Box(
        modifier
            .size(MINI_ROW)
            .graphicsLayer { scaleX = scale; scaleY = scale }
            .dockShadow(CircleShape, soft = com.sonora.ui.theme.expressiveLook())
            .glass(CircleShape, tint = ink.film ?: MaterialTheme.colorScheme.surfaceContainerHigh, matteChrome = false)
            .dockHighlight(CircleShape)
            .clip(CircleShape)
            .clickable(
                interactionSource = interaction,
                indication = com.sonora.ui.components.FocusRing(CircleShape),
                onClickLabel = "Show navigation",
                onClick = onClick
            )
            .semantics { role = Role.Button },
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            if (searchSelected) tab.icon else tab.selectedIcon,
            com.sonora.ui.theme.tr(tab.label),
            tint = if (searchSelected) ink.off else ink.on,
            modifier = Modifier.size(26.dp),
        )
    }
}

/** A hairline of light along the top edge, fading down, so the glass reads as lit from above. */
@Composable
internal fun Modifier.dockHighlight(shape: androidx.compose.ui.graphics.Shape): Modifier {
    if (com.sonora.ui.theme.expressiveLook()) return this
    val matte = com.sonora.ui.theme.matteMetallicLook()
    val light = Color.White.copy(
        alpha = when {
            matte -> 0.24f
            MaterialTheme.colorScheme.surface.luminance() < 0.5f -> 0.22f
            else -> 0.6f
        },
    )
    return this.border(
        1.dp,
        Brush.verticalGradient(listOf(light, light.copy(alpha = 0f), light.copy(alpha = if (matte) 0.10f else 0f))),
        shape,
    )
}

/**
 * What the dock draws in. Over Liquid Glass, as BitChord does it: white
 * icons and names on glass darkened a little, so they read over any colour
 * coming through, and the open tab on a dark see-through pill. Otherwise the
 * open tab is in the accent, on a soft lens of it.
 */
internal class DockInk(
    val on: Color, val off: Color, val search: Color,
    val lensTop: Color, val lensBottom: Color, val rimTop: Color, val rimBottom: Color,
    val film: Color?, val shade: androidx.compose.ui.graphics.Shadow?,
)

@Composable
internal fun dockInk(): DockInk {
    val scheme = MaterialTheme.colorScheme
    val ui by AppSettings.ui.collectAsState()
    // The Material look: a solid bar, the open tab in the secondary container (Material 3
    // Expressive's navigation bar), the others in the scheme's muted ink.
    if (ui.materialLook) return DockInk(
        on = scheme.onSecondaryContainer, off = scheme.onSurfaceVariant, search = scheme.onSurface,
        lensTop = scheme.secondaryContainer, lensBottom = scheme.secondaryContainer,
        rimTop = Color.Transparent, rimBottom = Color.Transparent,
        film = scheme.surfaceContainerHigh, shade = null,
    )
    if (ui.glassStyle == GlassStyle.MATTE) {
        // Dark smoked gunmetal navigation rail matching desktop `--rail-bg`;
        // active tab lifts onto brushed aluminium while the mini player above stays the single aluminium instrument.
        return DockInk(
            on = com.sonora.ui.theme.SonoraColors.InkDark,
            off = com.sonora.ui.theme.SonoraColors.TextSecondary,
            search = com.sonora.ui.theme.SonoraColors.AluminumLight,
            lensTop = com.sonora.ui.theme.SonoraColors.BrushedStop3,
            lensBottom = com.sonora.ui.theme.SonoraColors.BrushedStop4,
            rimTop = Color.White.copy(alpha = 0.85f),
            rimBottom = Color.Black.copy(alpha = 0.18f),
            film = com.sonora.ui.theme.SonoraColors.GunmetalSolid,
            shade = null,
        )
    }
    // The two Liquid Glass styles: the web player's (Liquid Glass) and Apple's frosted one (Frosted).
    val web = ui.glassStyle == GlassStyle.WEB
    val liquid =
        LocalBackdrop.current != null && liquidGlassOn() && (web || ui.glassStyle == GlassStyle.LIQUID)
    if (!liquid) {
        val a = scheme.primary
        // Over a glass dock with content showing through, the muted inactive tint
        // washes out and the icons vanish. Lift it toward white on a dark app, or
        // a strong ink on a light one, and give every glyph a faint shadow so it
        // reads over whatever colour is behind. A solid dock keeps the scheme tint.
        val overGlass = LocalBackdrop.current != null && liquidGlassOn()
        val dark = scheme.surface.luminance() <= 0.5f
        val off = when {
            !overGlass -> scheme.onSurfaceVariant
            dark -> Color.White.copy(alpha = 0.9f)
            else -> scheme.onSurface.copy(alpha = 0.82f)
        }
        val shade = if (overGlass) androidx.compose.ui.graphics.Shadow(
            Color.Black.copy(alpha = 0.3f),
            blurRadius = 5f
        ) else null
        return DockInk(
            a,
            off,
            scheme.onSurface,
            a.copy(alpha = 0.24f),
            a.copy(alpha = 0.14f),
            a.copy(alpha = 0.45f),
            a.copy(alpha = 0.08f),
            null,
            shade
        )
    }
    val dark = scheme.surface.luminance() <= 0.5f
    return DockInk(
        on = Color.White, off = Color.White.copy(alpha = 0.92f), search = Color.White,
        lensTop = Color.Black.copy(alpha = 0.36f), lensBottom = Color.Black.copy(alpha = 0.28f),
        rimTop = Color.White.copy(alpha = 0.24f), rimBottom = Color.White.copy(alpha = 0.04f),
        // The web player's glass is barely blurred, so what's behind stays sharp under the names:
        // it takes a dark smoke, under which white reads.
        film = if (web) com.sonora.ui.components.POSTER_SMOKE.copy(alpha = 0.42f) else Color.Black.copy(alpha = if (dark) 0.14f else 0.28f),
        shade = androidx.compose.ui.graphics.Shadow(
            Color.Black.copy(alpha = 0.35f),
            blurRadius = 6f
        ),
    )
}

/** A soft drop shadow so the dock floats over the page; a low, [soft] one for the Material look's solid bar. */
internal fun Modifier.dockShadow(shape: androidx.compose.ui.graphics.Shape, soft: Boolean = false): Modifier =
    if (soft) shadow(
        6.dp,
        shape,
        clip = false,
        ambientColor = Color.Black.copy(alpha = 0.18f),
        spotColor = Color.Black.copy(alpha = 0.22f)
    ) else shadow(
        18.dp,
        shape,
        clip = false,
        ambientColor = Color.Black.copy(alpha = 0.35f),
        spotColor = Color.Black.copy(alpha = 0.45f)
    )

/**
 * The lens's two edges, which travel separately: the edge in the direction
 * of travel leads and the far edge follows, so the lens stretches toward the
 * new tab and settles into it rather than sliding over as one block. Both
 * are critically damped, so it never overshoots.
 */
@Composable
internal fun rememberStretchingLens(
    index: Int,
    slot: Dp,
    style: DockLens = DockLens.STRETCH,
    dragCentre: Dp? = null
): Pair<() -> Dp, () -> Dp> {
    val currentIndex by rememberUpdatedState(index)
    val currentSlot by rememberUpdatedState(slot)
    val currentStyle by rememberUpdatedState(style)
    val currentCentre by rememberUpdatedState(dragCentre)
    var leftPos by remember { mutableFloatStateOf(slot.value * index) }
    var rightPos by remember { mutableFloatStateOf(slot.value * (index + 1)) }
    var leftVel by remember { mutableFloatStateOf(0f) }
    var rightVel by remember { mutableFloatStateOf(0f) }
    // The rubber lives in the width while scrubbing: the faster the scrub,
    // the wider the lens stretches, and the stretch melts back as the finger
    // slows  -  measured on the frame clock in the loop below, so holding
    // still melts it too, not only lifting the finger.
    var dragged by remember { mutableStateOf(false) }
    var stretchValue by remember { mutableFloatStateOf(1f) }
    var stretchVel by remember { mutableFloatStateOf(0f) }
    val trackSpring = spring<Float>(dampingRatio = 1f, stiffness = 2800f)
    val rubberLead = spring<Float>(dampingRatio = 0.55f, stiffness = 380f)
    val rubberTrail = spring<Float>(dampingRatio = 0.45f, stiffness = 240f)
    val stretchTrack = spring<Float>(dampingRatio = 0.5f, stiffness = 520f)
    val stretchReturn = spring<Float>(dampingRatio = 0.4f, stiffness = 300f)
    // One physics loop on the frame clock, never restarted: each edge is a
    // spring integrated by hand toward wherever it belongs  -  the finger's
    // span while scrubbing, its slot's span otherwise. Restarting animateTo
    // on every finger event starved the springs; this cannot starve.
    LaunchedEffect(Unit) {
        var lastFrame = 0L
        var prevCentreFrame: Float? = null
        var asleep = false
        while (true) {
            // Settled with no finger on it: no frames at all until the tab, the dock's size or a
            // finger changes. Asking for a frame every vsync at rest kept the app drawing forever.
            if (asleep) {
                val at = Triple(currentIndex, currentSlot, currentCentre)
                androidx.compose.runtime.snapshotFlow { Triple(currentIndex, currentSlot, currentCentre) }.first { it != at }
                asleep = false
                lastFrame = 0L
            }
            withFrameNanos { frame ->
                val dt = if (lastFrame == 0L) 0.016f else ((frame - lastFrame) / 1e9f).coerceIn(
                    0f,
                    0.032f
                )
                lastFrame = frame
                val slotV = currentSlot.value
                val centre = currentCentre
                val stretchTarget: Float
                val stretchSpring: SpringSpec<Float>
                if (centre != null) {
                    dragged = true
                    val speed = kotlin.math.abs(centre.value - (prevCentreFrame ?: centre.value))
                    prevCentreFrame = centre.value
                    stretchTarget = (1f + speed / slotV * 0.9f).coerceAtMost(1.45f)
                    stretchSpring = stretchTrack
                } else {
                    prevCentreFrame = null
                    stretchTarget = 1f
                    stretchSpring = stretchReturn
                }
                val toLeft: Float
                val toRight: Float
                val lead: SpringSpec<Float>
                val follow: SpringSpec<Float>
                if (centre != null) {
                    val half = slotV / 2 * stretchValue
                    toLeft = centre.value - half
                    toRight = centre.value + half
                    lead = trackSpring
                    follow = trackSpring
                } else {
                    toLeft = slotV * currentIndex
                    toRight = slotV * (currentIndex + 1)
                    val pair = if (dragged) rubberLead to rubberTrail else lensSprings(currentStyle)
                    lead = pair.first
                    follow = pair.second
                }
                val movingRight = toLeft > leftPos
                val lSpec = if (movingRight) follow else lead
                val rSpec = if (movingRight) lead else follow
                // Substeps: a stiff spring integrated once per frame is
                // numerically unstable at 60 Hz and the edges run away  -
                // small steps keep it exact at any frame rate.
                val steps = (dt / 0.0075f).toInt().coerceIn(1, 6)
                val h = dt / steps
                repeat(steps) {
                    val sAccel =
                        stretchSpring.stiffness * (stretchTarget - stretchValue) - 2f * stretchSpring.dampingRatio * kotlin.math.sqrt(
                            stretchSpring.stiffness
                        ) * stretchVel
                    stretchVel += sAccel * h
                    stretchValue += stretchVel * h
                    val lAccel =
                        lSpec.stiffness * (toLeft - leftPos) - 2f * lSpec.dampingRatio * kotlin.math.sqrt(
                            lSpec.stiffness
                        ) * leftVel
                    leftVel += lAccel * h
                    leftPos += leftVel * h
                    val rAccel =
                        rSpec.stiffness * (toRight - rightPos) - 2f * rSpec.dampingRatio * kotlin.math.sqrt(
                            rSpec.stiffness
                        ) * rightVel
                    rightVel += rAccel * h
                    rightPos += rightVel * h
                }
                // Watchdog: if the numbers ever go wrong, land on the target
                // instead of feeding an impossible width to the layout.
                if (!leftPos.isFinite() || !rightPos.isFinite() || kotlin.math.abs(leftPos) > 10000f || kotlin.math.abs(
                        rightPos
                    ) > 10000f
                ) {
                    leftPos = toLeft
                    rightPos = toRight
                    leftVel = 0f
                    rightVel = 0f
                }
                if (centre == null && kotlin.math.abs(toLeft - leftPos) < 0.01f && kotlin.math.abs(
                        toRight - rightPos
                    ) < 0.01f && kotlin.math.abs(leftVel) < 0.05f && kotlin.math.abs(rightVel) < 0.05f
                ) {
                    leftPos = toLeft
                    rightPos = toRight
                    leftVel = 0f
                    rightVel = 0f
                    dragged = false
                    if (kotlin.math.abs(stretchValue - 1f) < 0.001f && kotlin.math.abs(stretchVel) < 0.01f) {
                        stretchValue = 1f
                        stretchVel = 0f
                        asleep = true
                    }
                }
            }
        }
    }
    return ({ leftPos.dp } to { rightPos.dp })
}

/** The springs for the lens's leading and trailing edges, for each [DockLens]. */
internal fun lensSprings(style: DockLens): Pair<SpringSpec<Float>, SpringSpec<Float>> =
    when (style) {
        DockLens.STRETCH -> spring<Float>(dampingRatio = 1f, stiffness = 520f) to spring(
            dampingRatio = 1f,
            stiffness = 170f
        )
        // Underdamped edges: the front overshoots, the back catches up late and both wobble home.
        DockLens.JELLY -> spring<Float>(dampingRatio = 0.5f, stiffness = 480f) to spring(
            dampingRatio = 0.55f,
            stiffness = 190f
        )
        // Both edges on the same spring, so the lens keeps its width.
        DockLens.GLIDE -> spring<Float>(dampingRatio = 0.86f, stiffness = 360f).let { it to it }
    }
