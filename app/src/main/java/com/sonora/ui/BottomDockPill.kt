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

/**
 * The dock's glass pill with the tabs in it, at whatever size [modifier]
 * gives it. The tabs stay laid out at the open dock's width [full]; as
 * [fold] goes to 1 the pill's edges pass over them, the names fold away, the
 * other tabs fade, and the row slides so the open tab's middle lands
 * [anchor] in from the pill's start. While [folded], the pill as a whole
 * brings the dock back.
 */
@Composable
internal fun DockPill(
    c: ChromeContent,
    full: Dp,
    folded: Boolean,
    fold: () -> Float,
    anchor: Dp,
    modifier: Modifier
) {
    val haptics = com.sonora.ui.components.rememberHaptics()
    val ink = dockInk()
    val pill = RoundedCornerShape(percent = 50)
    // Never negative, whatever width the dock is given (see dockWidth).
    val slot = ((full - DOCK_INSET * 2) / maxOf(1, c.tabs.size)).coerceAtLeast(0.dp)
    val shown = c.selected?.takeIf { it in c.tabs.indices }
    // The lens rests where it last was while Search is open, faded out.
    var resting by remember { mutableIntStateOf(shown ?: 0) }
    if (shown != null) resting = shown
    // Press-and-drag across the dock: while a finger scrubs, the lens follows
    // the tab under it, and letting go on a tab opens it. A plain tap never
    // gets here  -  it stays with the items' own clicks  -  and [suppressTap]
    // swallows the one click a finished drag would otherwise leave behind.
    var dragTarget by remember { mutableStateOf<Int?>(null) }
    var suppressTap by remember { mutableStateOf(false) }
    // The finger itself, for the iOS feel: [fingerDown] grows the lens a
    // little while it's held, and [dragCentre] is where it sits in slot
    // space, so the lens can track it directly instead of chasing slots.
    var fingerDown by remember { mutableStateOf(false) }
    var dragCentre by remember { mutableStateOf<Dp?>(null) }
    val currentShown by rememberUpdatedState(shown)
    val currentContent by rememberUpdatedState(c)
    // Stretch, the default lens: at rest a soft pill behind the open tab; picking another, it lifts
    // off as a raised Liquid Glass lens bigger than the dock, flies across and lands back into the
    // pill with a small squash. Jelly and Glide keep their stretching lens; reduced motion glides.
    // The Material look: a solid bar with the open tab in a filled tonal pill that springs, with
    // a little bounce, to the tab picked (Material 3 Expressive's navigation bar), not glass.
    val expressive = com.sonora.ui.theme.expressiveLook()
    val hops = c.lens == DockLens.STRETCH && !expressive
    val motion = remember { PillMotion(resting.toFloat()) }
    val scrubbing = dragCentre != null
    LaunchedEffect(resting, hops, scrubbing) {
        if (!hops) return@LaunchedEffect
        if (scrubbing) {
            // Held and scrubbed: the raised lens rides under the finger.
            androidx.compose.runtime.snapshotFlow { dragCentre }.collect { centre ->
                centre?.let { motion.hold(it / slot - 0.5f) }
            }
            return@LaunchedEffect
        }
        val target = resting.toFloat()
        if (motion.x == target && motion.settled()) return@LaunchedEffect
        motion.takeOff()
        var last = -1L
        while (true) {
            val now = withFrameNanos { it }
            if (last >= 0) motion.step(target, ((now - last) / 1_000_000f).coerceAtMost(PILL_FRAME_MS))
            last = now
            if (motion.x == target && motion.settled()) break
        }
    }
    // The soft pill and the raised lens are in the page's own ink, not the accent: a neutral
    // light over a dark theme, a neutral shade over a light one.
    val softPill = MaterialTheme.colorScheme.onSurface
    // The raised lens is real glass where the phone can bend what's behind (Android 13+, blur on,
    // not Lite): the dock itself is recorded, over the page's own recording, so the tabs it
    // passes over swell and bend at its rim with a colour fringe.
    val lensSource = if (hops) com.sonora.ui.components.rememberLensSource() else null
    // The lens fades where it last was while Search is open.
    val lensAlpha by animateFloatAsState(
        if (shown != null) 1f else 0f,
        tween(260, easing = FastOutSlowInEasing),
        label = "lensAlpha"
    )
    Box(modifier) {
    Box(
        Modifier
            .fillMaxSize()
            .dockShadow(pill, soft = expressive)
            .lensSource(lensSource)
            .glass(pill, tint = ink.film ?: MaterialTheme.colorScheme.surfaceContainerHigh, matteChrome = false)
            .dockHighlight(pill)
            .clip(pill)
            .pointerInput(c.tabs.size, folded, slot) {
                // Folded, the overlay inside owns every touch (it expands the dock).
                if (!folded) {
                    val slotPx = slot.toPx()
                    val insetPx = DOCK_INSET.toPx()
                    val strayPx = 48.dp.toPx()
                    fun slotAt(x: Float): Int =
                        ((x - insetPx) / slotPx).toInt().coerceIn(0, currentContent.tabs.size - 1)

                    // The finger's centre in slot space, kept inside the end
                    // slots so the lens never slides past the dock.
                    fun centreAt(x: Float): Dp {
                        val half = slotPx / 2
                        // An empty range (no room for the tabs) would throw: it stays at the first.
                        return (x - insetPx).coerceIn(
                            half,
                            maxOf(half, slotPx * currentContent.tabs.size - half)
                        ).toDp()
                    }
                    awaitEachGesture {
                        // The initial pass watches the press before the items
                        // see it. The scrub is a long-press feature: a plain
                        // press or a quick swipe never engages it  -  the finger
                        // must hold still past the long-press timeout first.
                        val down = awaitFirstDown(
                            requireUnconsumed = false,
                            pass = PointerEventPass.Initial
                        )
                        suppressTap = false
                        var dragging = false
                        try {
                            // Phase one: wait out the long press. Only lifting
                            // early cancels it  -  the finger may already be
                            // moving; what counts is that it stayed down.
                            var lastX = down.position.x
                            val engaged = withTimeoutOrNull(160L) {
                                var alive = true
                                while (alive) {
                                    val e = awaitPointerEvent(PointerEventPass.Initial)
                                    val ch = e.changes.firstOrNull { it.id == down.id }
                                    if (ch == null || !ch.pressed) {
                                        alive = false
                                    } else {
                                        lastX = ch.position.x
                                    }
                                }
                                false
                            } ?: true
                            if (engaged) {
                                // Held: the lens swells, and scrubbing is live
                                // from exactly where the finger rests.
                                fingerDown = true
                                dragging = true
                                dragTarget = slotAt(lastX)
                                dragCentre = centreAt(lastX)
                                haptics.tick()
                                while (true) {
                                    val event = awaitPointerEvent(PointerEventPass.Initial)
                                    val change =
                                        event.changes.firstOrNull { it.id == down.id } ?: break
                                    if (!change.pressed) {
                                        change.consume()
                                        suppressTap = true
                                        val target = dragTarget
                                        val strayed =
                                            kotlin.math.abs(change.position.y - down.position.y) > strayPx
                                        if (target != null && !strayed && target != currentShown) {
                                            haptics.tick()
                                            currentContent.onSelect(target)
                                        }
                                        break
                                    }
                                    change.consume()
                                    dragCentre = centreAt(change.position.x)
                                    val s = slotAt(change.position.x)
                                    if (s != dragTarget) {
                                        dragTarget = s
                                        haptics.tick()
                                    }
                                }
                            }
                        } finally {
                            dragTarget = null
                            fingerDown = false
                            dragCentre = null
                        }
                    }
                }
            },
    ) {
        val (left, right) = rememberStretchingLens(dragTarget ?: resting, slot, if (expressive) DockLens.JELLY else c.lens, dragCentre)
        // Held, the lens swells a little, the way iOS's does; let go and it
        // springs back to its natural size.
        val lensScale by animateFloatAsState(
            if (fingerDown) 1.10f else 1f,
            spring(dampingRatio = 0.45f, stiffness = 400f),
            label = "lensScale"
        )

        Box(
            Modifier
                .layout { measurable, constraints ->
                    val inset = DOCK_INSET.roundToPx()
                    val w = (full - DOCK_INSET * 2).roundToPx().coerceAtLeast(0)
                    val h = (constraints.maxHeight - inset * 2).coerceAtLeast(0)
                    val placeable = measurable.measure(Constraints.fixed(w, h))
                    // From the open tab's own place to [anchor].
                    val slide = (anchor - DOCK_INSET - slot * (resting + 0.5f)).toPx() * fold()
                    layout(
                        constraints.maxWidth,
                        constraints.maxHeight
                    ) { placeable.place(inset + slide.roundToInt(), inset) }
                },
        ) {
            if (hops) {
                val matte = com.sonora.ui.theme.matteMetallicLook()
                Box(
                    Modifier
                        .offset { IntOffset((motion.x * slot.toPx()).roundToInt(), 0) }
                        .width(slot)
                        .fillMaxHeight()
                        .graphicsLayer {
                            val h = motion.hop
                            // Gone while it's up in the air as the lens; back as it lands, squashing wide and low.
                            alpha = lensAlpha * (1f - fold()).coerceIn(0f, 1f) * (1f - h.coerceIn(0f, 1f))
                            scaleX = 1f - 0.10f * h.coerceAtMost(0f)
                            scaleY = 1f + 0.14f * h.coerceAtMost(0f)
                        }
                        .clip(pill)
                        .background(
                            if (matte) Brush.verticalGradient(listOf(ink.lensTop, ink.lensBottom))
                            else Brush.verticalGradient(listOf(softPill.copy(alpha = 0.16f), softPill.copy(alpha = 0.07f))),
                        )
                        .border(
                            1.dp,
                            if (matte) Brush.verticalGradient(listOf(ink.rimTop, ink.rimBottom))
                            else Brush.verticalGradient(listOf(softPill.copy(alpha = 0.28f), softPill.copy(alpha = 0.04f))),
                            pill,
                        ),
                )
            } else Box(
                Modifier
                    .offset { IntOffset(left().roundToPx(), 0) }
                    .layout { measurable, constraints ->
                        val w = (right() - left()).roundToPx().coerceAtLeast(0)
                        val placeable =
                            measurable.measure(constraints.copy(minWidth = w, maxWidth = w))
                        layout(placeable.width, placeable.height) { placeable.place(0, 0) }
                    }
                    .fillMaxHeight()
                    .graphicsLayer {
                        alpha = lensAlpha * (1f - fold()).coerceIn(0f, 1f)
                        scaleX = lensScale
                        scaleY = lensScale
                    }
                    .clip(if (expressive) pill else LENS_SHAPE)
                    .background(Brush.verticalGradient(listOf(ink.lensTop, ink.lensBottom)))
                    .then(
                        if (expressive) Modifier else Modifier.border(
                            1.dp,
                            Brush.verticalGradient(listOf(ink.rimTop, ink.rimBottom)),
                            LENS_SHAPE
                        )
                    ),
            )
            Row(Modifier.fillMaxSize()) {
                c.tabs.forEachIndexed { i, tab ->
                    DockItem(
                        tab,
                        i == shown,
                        Modifier
                            .width(slot)
                            .fillMaxHeight()
                            // The other tabs fade as the edge reaches them.
                            .graphicsLayer {
                                if (i != resting) alpha = (1f - fold() * 1.6f).coerceIn(0f, 1f)
                            },
                        collapse = fold,
                        roomy = c.tabs.size <= ROOMY_TABS,
                    ) {
                        if (suppressTap) {
                            // The release that ended a drag: its selection
                            // already happened in the drag handler above.
                            suppressTap = false
                        } else {
                            if (i != shown) haptics.tick()
                            c.onSelect(i)
                        }
                    }
                }
            }
        }
        if (folded) {
            Box(
                Modifier
                    .matchParentSize()
                    .clickable(onClickLabel = "Show navigation", onClick = c.onExpand)
                    .semantics { role = Role.Button },
            )
        }
    }
    if (hops) {
        // The raised lens: a round piece of clear glass, about a tab wide and a little taller than
        // the dock. It grows out of the soft pill as it lifts, flies to the new tab at full size,
        // and there shrinks back into the pill as the pill fills in again. Where the phone can bend
        // what's behind it, the tabs under it swell and bend at its rim with a colour fringe.
        val dark = MaterialTheme.colorScheme.surface.luminance() <= 0.5f
        Box(
            Modifier
                .matchParentSize()
                .layout { measurable, constraints ->
                    val h = constraints.maxHeight
                    val up = motion.hop.coerceIn(0f, 1f)
                    val round = maxOf(slot.toPx(), h * LENS_HEIGHT)
                    val w = androidx.compose.ui.util.lerp(slot.toPx(), round, up)
                    val lh = androidx.compose.ui.util.lerp(h - DOCK_INSET.toPx() * 2, round, up)
                    val placeable = measurable.measure(Constraints.fixed(w.roundToInt().coerceAtLeast(0), lh.roundToInt().coerceAtLeast(0)))
                    layout(constraints.maxWidth, h) {
                        val slide = (anchor - DOCK_INSET - slot * (resting + 0.5f)).toPx() * fold()
                        val centre = DOCK_INSET.toPx() + slot.toPx() * (motion.x + 0.5f) + slide
                        placeable.place((centre - w / 2f).roundToInt(), ((h - lh) / 2f).roundToInt())
                    }
                }
                .graphicsLayer {
                    // Fully there for most of the hop, fading only in the last moment of landing.
                    alpha = (motion.hop / 0.3f).coerceIn(0f, 1f) * lensAlpha * (1f - fold()).coerceIn(0f, 1f)
                }
                .raisedLens(lensSource, pill, dark)
                .border(
                    1.dp,
                    Brush.linearGradient(
                        0f to Color.White.copy(alpha = if (dark) 0.55f else 0.85f),
                        0.5f to Color.White.copy(alpha = if (dark) 0.08f else 0.2f),
                        1f to Color.White.copy(alpha = if (dark) 0.35f else 0.6f),
                    ),
                    pill,
                ),
        )
    }
    }
}

/** The longest a frame counts for in the dock pill's motion, in milliseconds. */
internal const val PILL_FRAME_MS = 20f

/** The raised lens's size against the dock's height: a little taller, as BitChord's is. */
internal const val LENS_HEIGHT = 1.18f

/**
 * The dock pill's hop, stepped by hand so each frame's time can be capped: its place, a spring
 * toward the open slot (damping 0.9, stiffness 520), and its height, which rises over the
 * first 90 ms, stays up until the lens is over the new tab, and then falls back on a looser
 * spring (0.72, 300), dipping once below rest as it lands: the squash. Held under a finger it stays up where the finger is.
 */
internal class PillMotion(start: Float) {
    var x by mutableFloatStateOf(start)
    var hop by mutableFloatStateOf(0f)
    private var vx = 0f
    private var vh = 0f
    /** How far into the rise, in milliseconds; past [RISE_MS] the height is on its spring. */
    private var lift = RISE_MS
    /** The height the rise started from: picked again mid-hop, it carries on from where it is. */
    private var from = 0f

    fun takeOff() {
        from = hop.coerceAtLeast(0f)
        lift = 0f
    }

    /** Up, at [at] (in slots), under a finger. */
    fun hold(at: Float) {
        x = at
        vx = 0f
        hop = 1f
        vh = 0f
        lift = RISE_MS
    }

    fun settled() = kotlin.math.abs(vx) < 0.001f && kotlin.math.abs(hop) < 0.001f && kotlin.math.abs(vh) < 0.001f && lift >= RISE_MS

    fun step(target: Float, ms: Float) {
        // Small steps keep the springs steady whatever the frame's length.
        var left = ms / 1000f
        while (left > 0f) {
            val dt = minOf(left, 0.004f)
            left -= dt
            vx += (-X_STIFF * (x - target) - X_DAMP * vx) * dt
            x += vx * dt
            if (lift < RISE_MS) {
                lift += dt * 1000f
                hop = from + (1f - from) * FastOutSlowInEasing.transform((lift / RISE_MS).coerceAtMost(1f))
                vh = 0f
            } else if (kotlin.math.abs(x - target) > ARRIVED) {
                // Still on its way: it stays up, at full size, until it's over the new tab.
                hop = 1f
                vh = 0f
            } else {
                vh += (-H_STIFF * hop - H_DAMP * vh) * dt
                hop += vh * dt
            }
        }
        if (kotlin.math.abs(x - target) < 0.001f && kotlin.math.abs(vx) < 0.001f) { x = target; vx = 0f }
        if (lift >= RISE_MS && kotlin.math.abs(hop) < 0.001f && kotlin.math.abs(vh) < 0.001f) { hop = 0f; vh = 0f }
    }

    private companion object {
        const val RISE_MS = 90f
        /** How close to the new tab, in tabs, the lens is before it starts to land. */
        const val ARRIVED = 0.12f
        // Flies across quickly without wobbling about the new place, then lands with a small squash.
        const val X_STIFF = 520f
        val X_DAMP = 2f * 0.9f * kotlin.math.sqrt(520f)
        const val H_STIFF = 300f
        val H_DAMP = 2f * 0.72f * kotlin.math.sqrt(300f)
    }
}
