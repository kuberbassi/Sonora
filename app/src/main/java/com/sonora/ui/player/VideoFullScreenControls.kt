package com.sonora.ui.player

import android.content.pm.ActivityInfo
import android.provider.Settings
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.Image
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import com.sonora.data.model.artworkAt
import coil3.request.allowHardware
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sonora.data.innertube.VideoQuality
import com.sonora.data.model.Song
import com.sonora.ui.LyricsState
import com.sonora.ui.formatTime
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.theme.Icon
import com.sonora.ui.theme.Text
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import androidx.compose.runtime.produceState
import androidx.compose.runtime.withFrameNanos
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

/** The controls over the picture: the song and the way back on top, the transport in the middle, time and options below. */
@Composable
@OptIn(ExperimentalLayoutApi::class)
internal fun VideoControls(
    state: PlayerUiState,
    position: () -> Long,
    buffered: () -> Long,
    actions: PlayerActions,
    page: VideoPage,
    crop: Boolean,
    onCrop: () -> Unit,
    liked: Boolean,
    onLike: () -> Unit,
    commentsOpen: Boolean,
    onComments: (Boolean) -> Unit,
    lyricsOpen: Boolean,
    onLyrics: (Boolean) -> Unit,
    ambient: Boolean,
    onAmbient: () -> Unit,
    moreOpen: Boolean,
    onMore: () -> Unit,
    onScrubbing: (Boolean) -> Unit,
    menuOpen: Boolean,
    onMenu: (Boolean) -> Unit,
    onTouch: () -> Unit,
    onSeekBy: (Boolean) -> Unit,
    onExit: () -> Unit,
) {
    val song = state.song
    val animate = !state.ui.reduceAnimation && !state.ui.liteMode
    val haptics = com.sonora.ui.components.rememberHaptics()
    var previousRolls by remember { mutableIntStateOf(0) }
    var nextRolls by remember { mutableIntStateOf(0) }
    val white = Color.White
    Box(
        Modifier
            .fillMaxSize()
            // Shade at the top and bottom so the white controls read over any picture.
            .drawBehind {
                drawRect(
                    Brush.verticalGradient(
                        0f to Color.Black.copy(alpha = 0.62f),
                        0.3f to Color.Transparent,
                        0.62f to Color.Transparent,
                        1f to Color.Black.copy(alpha = 0.72f)
                    )
                )
            }
            .padding(start = 32.dp, top = 16.dp, end = 32.dp, bottom = 16.dp),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .align(Alignment.TopStart),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(Modifier.weight(1f)) {
                Text(
                    song.title,
                    color = white,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                if (song.artist.isNotBlank()) {
                    Text(
                        song.artist,
                        color = white.copy(alpha = 0.75f),
                        fontSize = 14.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
            Box {
                QualityButton(page, onClick = { onMenu(true) })
                QualityMenu(page, menuOpen, onDismiss = { onMenu(false) }, onPick = { onMenu(false); page.choose(it) })
            }
            Spacer(Modifier.width(4.dp))
            ControlIcon(ImageVector.vectorResource(AppIcons.FullscreenExit), "Exit full screen", onExit)
        }

        Row(
            Modifier.align(Alignment.Center),
            horizontalArrangement = Arrangement.spacedBy(36.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ControlTap(
                "Rewind 10 seconds",
                {
                    onTouch(); haptics.pattern(com.sonora.ui.components.Haptics.Pattern.PREVIOUS); previousRolls++; onSeekBy(
                    false
                )
                }) {
                JumpGlyph(false, 10, previousRolls, white, animate, Modifier.size(34.dp))
            }
            ControlTap(if (state.isPlaying) "Pause" else "Play", {
                onTouch()
                haptics.pattern(if (state.isPlaying) com.sonora.ui.components.Haptics.Pattern.PAUSE else com.sonora.ui.components.Haptics.Pattern.PLAY)
                actions.togglePlay()
            }, size = 76) {
                PlayPauseGlyph(state.isPlaying, white, animate, Modifier.size(52.dp))
            }
            ControlTap(
                "Forward 10 seconds",
                {
                    onTouch(); haptics.pattern(com.sonora.ui.components.Haptics.Pattern.NEXT); nextRolls++; onSeekBy(
                    true
                )
                }) {
                JumpGlyph(true, 10, nextRolls, white, animate, Modifier.size(34.dp))
            }
        }

        // The seek bar's lyric preview and part marks, read from the same
        // synced lyrics the big player reads.
        val synced =
            (state.lyrics as? LyricsState.Found)?.lyrics as? com.sonora.data.lyrics.Lyrics.Synced
        val lyricsSettings by com.sonora.data.settings.AppSettings.lyrics.collectAsState()
        val offsetMs = com.sonora.data.lyrics.lyricsOffset(
            lyricsSettings.offsets[state.song.videoId],
            (state.lyrics as? LyricsState.Found)?.lyrics
        )
        val marks = remember(synced, offsetMs) {
            synced?.let { com.sonora.data.lyrics.SongParts.marks(it).map { ms -> ms - offsetMs } }
                .orEmpty()
        }
        val lyricAt: ((Long) -> String?)? =
            if (state.ui.lyricScrubPreview && synced != null) {
                { ms ->
                    synced.lines.lastOrNull { it.startMs <= ms + offsetMs }?.text?.takeIf { it.isNotBlank() }
                }
            } else null

        Column(Modifier
            .fillMaxWidth()
            .align(Alignment.BottomCenter)) {
            VideoSeekBar(
                position,
                buffered,
                state.durationMs,
                onSeek = { onTouch(); actions.seekTo(it) },
                playing = state.isPlaying,
                wavy = state.ui.wavySeekbar && !state.ui.reduceAnimation,
                visualizer = state.ui.seekbarWaveform && !state.ui.wavySeekbar,
                lyricAt = lyricAt,
                marks = marks,
                onScrubbing = onScrubbing
            ) {
                // Shifted by the buttons' own inset, so the first glyph's edge lines up
                // with the seek bar's start, the way the time lines up with its end.
                Row(
                    Modifier.offset(x = (-9).dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    ControlIcon(
                        ImageVector.vectorResource(if (liked) AppIcons.Favorite else AppIcons.FavoriteBorder),
                        if (liked) "Remove from Liked" else "Like",
                        onClick = {
                            onTouch()
                            haptics.pattern(if (liked) com.sonora.ui.components.Haptics.Pattern.OFF else com.sonora.ui.components.Haptics.Pattern.LIKE)
                            onLike()
                        },
                    )
                    if (state.ui.commentsButton) {
                        Spacer(Modifier.width(4.dp))
                        ControlIcon(
                            ImageVector.vectorResource(AppIcons.Chat),
                            "Comments",
                            onClick = { onTouch(); onComments(!commentsOpen) },
                        )
                    }
                    Spacer(Modifier.width(4.dp))
                    ControlIcon(
                        PlayerIcons.Lyrics,
                        "Lyrics",
                        onClick = { onTouch(); onLyrics(!lyricsOpen) },
                    )
                    // The extras unfold without a clip edge: their slot widens
                    // while they fade and grow in over it, and narrows as they go.
                    // The slot fits the ambient and the fill and fit buttons,
                    // and the picture in picture one too when the player offers it.
                    val extraTarget = if (actions.pictureInPicture != null) 144.dp else 96.dp
                    val extraW by animateDpAsState(
                        targetValue = if (moreOpen) extraTarget else 0.dp,
                        animationSpec = if (animate) tween(220) else snap(),
                        label = "moreWidth",
                    )
                    if (extraW > 0.5.dp) {
                        Box(Modifier.width(extraW)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Spacer(Modifier.width(4.dp))
                                Box(
                                    Modifier.graphicsLayer {
                                        val f = (extraW / extraTarget).coerceIn(0f, 1f)
                                        alpha = f
                                        scaleX = 0.8f + 0.2f * f
                                        scaleY = 0.8f + 0.2f * f
                                    }
                                ) {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        ControlIcon(
                                            ImageVector.vectorResource(AppIcons.Ambient),
                                            "Ambient mode",
                                            onClick = onAmbient,
                                        )
                                        Spacer(Modifier.width(4.dp))
                                        ControlIcon(
                                            ImageVector.vectorResource(AppIcons.AspectRatio),
                                            if (crop) "Fit the whole picture" else "Fill the screen",
                                            onClick = onCrop,
                                        )
                                        actions.pictureInPicture?.let { pip ->
                                            Spacer(Modifier.width(4.dp))
                                            ControlIcon(
                                                ImageVector.vectorResource(AppIcons.PictureInPicture),
                                                "Picture in picture",
                                                onClick = { onTouch(); pip() },
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Spacer(Modifier.width(4.dp))
                    ControlIcon(
                        ImageVector.vectorResource(AppIcons.ChevronRight),
                        "More controls",
                        onClick = { onTouch(); onMore() },
                        modifier = Modifier.graphicsLayer { rotationZ = if (moreOpen) 180f else 0f },
                    )
                }
            }
        }
    }
}

/** The big player's own seek bar, shared: it reads the seek settings itself: thickness, thumb, colour, the wavy style and the beat waves: and scrubs the way it does there. Under it, a row: what the caller puts at its left, and the time at its right: elapsed, then the length. */
@Composable
private fun VideoSeekBar(
    position: () -> Long,
    buffered: () -> Long,
    durationMs: Long,
    onSeek: (Long) -> Unit,
    playing: Boolean,
    wavy: Boolean,
    visualizer: Boolean,
    lyricAt: ((Long) -> String?)?,
    marks: List<Long>,
    onScrubbing: (Boolean) -> Unit,
    belowLeft: @Composable () -> Unit
) {
    // The shared bar centres its track in a tall touch box; the row under it
    // rides up over the box's empty lower half, so it sits by the track.
    val look = com.sonora.data.settings.AppSettings.ui.collectAsState().value
    val base = look.seekbarThickness.dp.dp
    val emptyBelow = (maxOf(48.dp, base * 6f) - base) / 2f
    val shownMs by remember(durationMs) {
        derivedStateOf {
            position().coerceIn(0L, durationMs.takeIf { it > 0 } ?: Long.MAX_VALUE) / 1000 * 1000
        }
    }
    Column {
        SeekBar(
            position = position,
            buffered = buffered,
            durationMs = durationMs,
            onSeek = onSeek,
            wavy = wavy,
            playing = playing,
            lyricAt = lyricAt,
            marks = marks,
            visualizer = visualizer,
            showTimes = false,
            onScrubbing = onScrubbing,
        )
        Row(
            Modifier
                .fillMaxWidth()
                // Rides up over the bar's touch box, and gives the ridden-up height back:
                // an offset alone leaves it as dead space under the row, which is what
                // made the bottom margin so much fatter than the top's.
                .layout { measurable, constraints ->
                    val placeable = measurable.measure(constraints)
                    val shift = (emptyBelow - 8.dp).roundToPx()
                    layout(placeable.width, (placeable.height - shift).coerceAtLeast(0)) { placeable.placeRelative(0, -shift) }
                }
                .padding(top = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            belowLeft()
            Spacer(Modifier.weight(1f))
            Text(
                formatTime(shownMs) + " / " + formatTime(durationMs),
                color = Color.White,
                fontSize = 13.sp,
                fontWeight = FontWeight.Medium,
                style = TextStyle(
                    fontFeatureSettings = "tnum",
                    lineHeightStyle = LineHeightStyle(
                        LineHeightStyle.Alignment.Center,
                        LineHeightStyle.Trim.Both
                    )
                )
            )
        }
    }
}

/**
 * The badge for a size: the mark for its tier, all one family: 8K at the
 * top, then 4K, 2K, HD, and SD for the small sizes.
 */
private fun qualityBadge(rung: Int): Int = when {
    rung >= 4320 -> AppIcons.Badge8K
    rung >= 2160 -> AppIcons.Badge4K
    rung >= 1440 -> AppIcons.Badge2K
    rung >= 720 -> AppIcons.BadgeHD
    else -> AppIcons.BadgeSD
}

/**
 * The quality button: the badge of the size being watched: the one chosen,
 * or, on Auto, the one playing now. Before any size is known, the plain
 * HQ mark.
 */
@Composable
private fun QualityButton(page: VideoPage, onClick: () -> Unit) {
    val rung = if (page.chosen == VideoQuality.AUTO) page.playing else page.chosen
    Box(Modifier.testTag("video-quality")) {
        ControlIcon(
            ImageVector.vectorResource(if (rung > 0) qualityBadge(rung) else AppIcons.HighQuality),
            "Video quality",
            onClick = onClick,
        )
    }
}

/**
 * The sizes to choose from: Auto, which says the size it is playing at, then
 * each size the video comes in that this phone can decode. The one chosen is ticked.
 */
@Composable
private fun QualityMenu(
    page: VideoPage,
    open: Boolean,
    onDismiss: () -> Unit,
    onPick: (Int) -> Unit
) {
    val choices = remember(open) { if (open) page.choices() else emptyList() }
    DropdownMenu(expanded = open, onDismissRequest = onDismiss) {
        if (page.playing > 0) {
            Text(
                com.sonora.i18n.Tr.f("Playing at {0}", VideoQuality.label(page.playing)),
                fontSize = 12.sp,
                color = androidx.compose.material3.MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
            )
        }
        choices.forEach { rung ->
            val label =
                if (rung == VideoQuality.AUTO && page.playing > 0 && page.chosen == VideoQuality.AUTO) {
                    com.sonora.i18n.Tr.t("Auto") + " · " + VideoQuality.label(page.playing)
                } else VideoQuality.label(rung)
            DropdownMenuItem(
                text = { Text(label) },
                onClick = { onPick(rung) },
                trailingIcon = if (rung == page.chosen) {
                    { Icon(ImageVector.vectorResource(AppIcons.Check), null, Modifier.size(18.dp)) }
                } else null,
            )
        }
    }
}

@Composable
private fun ControlIcon(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    tint: Color = Color.White,
    modifier: Modifier = Modifier
) {
    Box(
        modifier
            .size(44.dp)
            .clip(CircleShape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = com.sonora.ui.components.FocusRing(CircleShape),
                onClick = onClick
            ),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, label, Modifier.size(26.dp), tint = tint)
    }
}

@Composable
private fun ControlTap(
    label: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    size: Int = 60,
    content: @Composable () -> Unit
) {
    Box(
        Modifier
            .size(size.dp)
            .clip(CircleShape)
            .background(Color.Black.copy(alpha = 0.28f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = com.sonora.ui.components.FocusRing(CircleShape),
                enabled = enabled,
                onClick = onClick
            )
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) { content() }
}

/**
 * Turns the screen on its side while [on] holds, and gives back the
 * orientation it had after. With auto-rotate on, either side follows the
 * phone; with rotation locked, the screen still goes sideways (that's what
 * the button asks for) but stays on the one side.
 */
@Composable
internal fun TurnScreen(on: Boolean) {
    val context = LocalContext.current
    DisposableEffect(on) {
        var ctx: android.content.Context? = context
        while (ctx is android.content.ContextWrapper && ctx !is android.app.Activity) ctx =
            ctx.baseContext
        val activity = ctx as? android.app.Activity
        if (!on || activity == null) return@DisposableEffect onDispose {}
        val before = activity.requestedOrientation
        val autoRotate = runCatching {
            Settings.System.getInt(
                activity.contentResolver,
                Settings.System.ACCELEROMETER_ROTATION,
                0
            ) == 1
        }.getOrDefault(false)
        activity.requestedOrientation =
            if (autoRotate) ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE
        onDispose { activity.requestedOrientation = before }
    }
}
