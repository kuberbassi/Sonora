package com.sonora.ui.player

import com.sonora.ui.theme.AppShapes

import com.sonora.ui.components.posterGlass
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.layout.onPlaced
import kotlinx.coroutines.flow.first
import android.content.Context
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.provider.Settings
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.animation.core.spring
import com.sonora.ui.theme.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import com.sonora.ui.theme.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.withFrameMillis
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.tween
import com.sonora.data.lyrics.LyricLine
import com.sonora.data.lyrics.sungUntilMs
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.constrainWidth
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.sp
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.zIndex
import androidx.media3.common.Player
import com.sonora.data.lyrics.Lyrics
import com.sonora.data.model.ROW_ART_PX
import com.sonora.data.model.Song
import com.sonora.data.model.artworkAt
import com.sonora.data.settings.AppSettings
import com.sonora.playback.ShuffleMode
import com.sonora.playback.next
import com.sonora.ui.components.Haptics
import com.sonora.playback.SleepTimer
import com.sonora.ui.LyricsState
import com.sonora.ui.components.Artwork
import com.sonora.ui.components.FloatingDialog
import com.sonora.ui.components.NowPlayingBars
import com.sonora.ui.components.SheetButton
import com.sonora.ui.components.glass
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.theme.SonoraColors
import com.sonora.ui.theme.matteMetallicLook
import androidx.compose.foundation.border

internal val QUEUE_ROW = 64.dp

/**
 * The queue inside the player: now playing, then what's next. Rows drag by
 * their handle (or a long press) to reorder; the move is sent once, on drop.
 * Shuffle from the player's button reorders the queue itself ([shuffled]), so rows still drag.
 * The player's own shuffle mode (from the notification, say) plays out of list order: no drag then.
 * Songs smart shuffle mixed in carry a small sparkle.
 */
@Composable
fun QueuePane(
    queue: List<Song>,
    currentIndex: Int,
    upNext: List<Int>,
    isPlaying: Boolean,
    shuffle: Boolean,
    onPlayIndex: (Int) -> Unit,
    onRemoveIndex: (Int) -> Unit,
    onMove: (Int, Int) -> Unit,
    modifier: Modifier = Modifier,
    smartShuffle: Boolean = false,
    /** Shuffled by reordering the queue: still in play order, so rows drag. */
    shuffled: Boolean = false,
    /** Apple Music's words for what comes after the queue. */
    appleWords: Boolean = false,
    /** Empties Up Next, the song playing keeps on. */
    onClearUpNext: () -> Unit = {},
) {
    // A song started on its own carries on with its radio even with AutoPlay off (see PlaybackService.radioWanted).
    val far = com.sonora.data.connect.Connect.controlling.collectAsState().value
    val autoplay = far?.state?.autoplay ?: AppSettings.playback.collectAsState().value.autoplay ||
            queue.count { it.queueTier != com.sonora.data.model.QueueTier.AUTOPLAY } == 1
    val haptics = com.sonora.ui.components.rememberHaptics()
    val rowPx = with(LocalDensity.current) { QUEUE_ROW.toPx() }
    // A local copy of the upcoming order, so a drag can move rows before the player hears of it.
    val order = remember { mutableStateListOf<Int>() }
    var dragging by remember { mutableStateOf<Int?>(null) }
    var dragStartPos by remember { mutableIntStateOf(0) }
    var dragStartOrder by remember { mutableStateOf(emptyList<Int>()) }
    var dragOffset by remember { mutableFloatStateOf(0f) }
    // Drag gestures outlive the list they started with (a row keeps its key
    // when the song ends and the queue moves on), so they read the latest.
    val currentUpNext by rememberUpdatedState(upNext)
    val currentOnMove by rememberUpdatedState(onMove)
    LaunchedEffect(upNext) {
        if (dragging == null) {
            order.clear()
            order.addAll(upNext)
        }
    }
    // Each row's key is its song and which copy of it this is, not its place in the queue: a
    // drop or a removal moves every place after it, and keyed by place, each of those rows
    // was dropped and made afresh, blinking out and back in, just as the drop landed.
    val rowKeys = remember(queue) { com.sonora.ui.library.songKeys(queue) }
    // The dropped row settles from where the finger left it into its place, rather than
    // jumping the last part of a row.
    val settleScope = androidx.compose.runtime.rememberCoroutineScope()
    val settle = remember { androidx.compose.animation.core.Animatable(0f) }
    var settlingKey by remember { mutableStateOf<String?>(null) }
    val list = rememberLazyListState()
    val canDrag = !shuffle
    // The held row passes over whole rows as its offset grows: each one it passes trades places with it.
    fun stepThrough(index: Int) {
        val at = order.indexOf(index)
        if (at < 0) return
        val steps = (dragOffset / rowPx).roundToInt()
        val target = (at + steps).coerceIn(0, order.lastIndex)
        if (target != at) {
            // The list keeps its place by the first row on screen's key. Held near the top, that
            // row is often the held one: moved, the list scrolled after it, the row ran on past the
            // finger, and once its slot left the screen the list dropped it and the drag with it.
            // The list is kept where it is, by place, instead.
            list.requestScrollToItem(list.firstVisibleItemIndex, list.firstVisibleItemScrollOffset)
            order.add(target, order.removeAt(at))
            dragOffset -= (target - at) * rowPx
            haptics.tick()
        }
    }
    // A row held near the top or bottom of a long queue scrolls the list, faster the closer it
    // is to the edge. The row moves with the content as it scrolls, so it is carried back by the
    // same amount and stays under the finger, passing rows as the list goes by beneath it.
    val edgePx = with(LocalDensity.current) { QUEUE_ROW.toPx() * 1.2f }
    val maxSpeed = with(LocalDensity.current) { 1400.dp.toPx() }
    LaunchedEffect(dragging) {
        val held = dragging ?: return@LaunchedEffect
        val key = "q" + rowKeys.getOrElse(held) { "$held" }
        var last = 0L
        while (dragging == held) {
            val now = androidx.compose.runtime.withFrameNanos { it }
            val dt = if (last == 0L) 0f else ((now - last) / 1_000_000_000f).coerceAtMost(0.05f)
            last = now
            val info = list.layoutInfo
            val row = info.visibleItemsInfo.firstOrNull { it.key == key } ?: continue
            val top = row.offset + dragOffset
            val bottom = top + row.size
            val start = info.viewportStartOffset.toFloat()
            val end = info.viewportEndOffset.toFloat()
            val speed = when {
                top < start + edgePx -> -maxSpeed * ((start + edgePx - top) / edgePx).coerceIn(0f, 1f)
                bottom > end - edgePx -> maxSpeed * ((bottom - (end - edgePx)) / edgePx).coerceIn(0f, 1f)
                else -> 0f
            }
            if (speed == 0f || dt == 0f) continue
            val moved = list.scrollBy(speed * dt)
            if (moved != 0f) {
                dragOffset += moved
                stepThrough(held)
            }
        }
    }

    // The songs already played (before the current one in the queue, and not still to come),
    // folded away under one row: open it to see them, tap one to play it again.
    val played = remember(queue.size, currentIndex, upNext) {
        val ahead = upNext.toHashSet()
        (0 until currentIndex.coerceAtMost(queue.size)).filter { it !in ahead }
    }
    var playedOpen by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(false) }

    LazyColumn(modifier, state = list, contentPadding = PaddingValues(bottom = 12.dp)) {
        if (played.isNotEmpty()) {
            item(key = "played-label") {
                Row(
                    Modifier.fillMaxWidth().clip(AppShapes.small)
                        .clickable(onClickLabel = if (playedOpen) "Hide played songs" else "Show played songs") { playedOpen = !playedOpen }
                        .padding(vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        com.sonora.i18n.Tr.f("Played · {0}", played.size),
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.weight(1f),
                    )
                    Icon(
                        ImageVector.vectorResource(if (playedOpen) AppIcons.KeyboardArrowUp else AppIcons.KeyboardArrowDown),
                        null, Modifier.size(22.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            if (playedOpen) itemsIndexed(played, key = { _, index -> "p" + rowKeys.getOrElse(index) { "$index" } }) { _, index ->
                val song = queue.getOrNull(index) ?: return@itemsIndexed
                Box(Modifier.animateItem().graphicsLayer { alpha = 0.7f }) {
                    QueueRow(song, isCurrent = false, isPlaying = false, handle = false, onClick = { onPlayIndex(index) }, onRemove = { onRemoveIndex(index) })
                }
            }
        }
        queue.getOrNull(currentIndex)?.let { current ->
            item(key = "now-label") { PaneLabel("Now playing") }
            item(key = "now") {
                QueueRow(current, isCurrent = true, isPlaying = isPlaying, handle = false, onClick = {}, onRemove = null)
            }
        }
        item(key = "autoplay") {
            Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(ImageVector.vectorResource(AppIcons.AllInclusive), null, Modifier.size(24.dp), tint = MaterialTheme.colorScheme.onSurface)
                Column(Modifier.weight(1f).padding(start = 14.dp)) {
                    Text(if (appleWords && autoplay && !shuffle && !shuffled && !smartShuffle) "AutoPlay" else "Up next",
                        style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    Text(
                        when {
                            shuffle -> "Shuffled · turn shuffle off to reorder"
                            shuffled -> "Shuffled · drag to change the order"
                            smartShuffle -> "Smart shuffle · similar songs are marked with a sparkle"
                            autoplay && appleWords -> "Similar music will keep playing"
                            autoplay -> "Similar music keeps playing after these"
                            else -> "Playback stops after these"
                        },
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                QueueMenu(
                    songs = remember(queue, currentIndex, upNext) {
                        (listOf(currentIndex) + upNext).mapNotNull { queue.getOrNull(it) }.filter { keepsInPlaylist(it.videoId) }
                    },
                    canClear = upNext.isNotEmpty(),
                    onClear = onClearUpNext,
                )
            }
        }
        itemsIndexed(order, key = { _, index -> "q" + rowKeys.getOrElse(index) { "$index" } }) { pos, index ->
            val song = queue.getOrNull(index) ?: return@itemsIndexed
            val isDragged = dragging == index
            val rowKey = rowKeys.getOrElse(index) { "$index" }
            val settling = settlingKey == rowKey
            val currentRowKey by rememberUpdatedState(rowKey)
            val lift by animateFloatAsState(if (isDragged) 1.03f else 1f, label = "lift")
            Box(
                Modifier
                    .zIndex(if (isDragged || settling) 1f else 0f)
                    .graphicsLayer {
                        translationY = if (isDragged) dragOffset else if (settlingKey == rowKey) settle.value else 0f
                        scaleX = lift
                        scaleY = lift
                    }
                    // Held or settling, the row is placed by the drag and the settle alone.
                    .then(if (isDragged || settling) Modifier else Modifier.animateItem())
                    .then(
                        if (!canDrag) Modifier else Modifier.pointerInput(index) {
                            detectDragGesturesAfterLongPress(
                                onDragStart = {
                                    haptics.press()
                                    dragging = index
                                    dragStartPos = order.indexOf(index)
                                    dragStartOrder = order.toList()
                                    dragOffset = 0f
                                },
                                onDragEnd = {
                                    val from = dragStartPos
                                    val to = order.indexOf(index)
                                    val move = queueDragMove(dragStartOrder, from, to, currentUpNext)
                                    if (move != null) currentOnMove(move.first, move.second)
                                    // Nothing moved (let go short of another row, too): the rows go back to Up next
                                    // as it is now. It may have moved on while the row was held (the song ended, radio
                                    // came in), which the rows don't follow mid-drag; kept as they were, they went on
                                    // listing the song now playing as still to come until the queue next changed.
                                    else if (order.toList() != currentUpNext) { order.clear(); order.addAll(currentUpNext) }
                                    // From where the finger let go into the row's place.
                                    val left = dragOffset
                                    val key = currentRowKey
                                    if (left != 0f) settlingKey = key
                                    dragging = null
                                    dragOffset = 0f
                                    // Undispatched, so the row is at [left] in the same frame the drag lets go of it.
                                    if (left != 0f) settleScope.launch(start = kotlinx.coroutines.CoroutineStart.UNDISPATCHED) {
                                        settle.snapTo(left)
                                        settlingKey = key
                                        try {
                                            settle.animateTo(0f, spring(dampingRatio = 1f, stiffness = 700f))
                                        } finally {
                                            if (settlingKey == key) settlingKey = null
                                        }
                                    }
                                },
                                onDragCancel = {
                                    order.clear(); order.addAll(currentUpNext)
                                    dragging = null
                                    dragOffset = 0f
                                },
                            ) { change, amount ->
                                change.consume()
                                dragOffset += amount.y
                                stepThrough(index)
                            }
                        },
                    ),
            ) {
                Column {
                    QueueRow(song, isCurrent = false, isPlaying = false, handle = canDrag, onClick = { onPlayIndex(index) }, onRemove = { onRemoveIndex(index) })
                }
            }
            if (pos == order.lastIndex) Spacer(Modifier.height(8.dp))
        }
    }
}

/**
 * The queue move (from, to, as queue indices) for an Up Next row dragged from place [from] to
 * place [to] of [started], the rows as they were when the drag began; null when the queue has
 * moved on under the finger so far that either row has left [upNext]. Read from the rows as
 * they are at the drop, a song ending mid-drag moved the wrong row, or read past the end of
 * the list and closed the app.
 */
internal fun queueDragMove(started: List<Int>, from: Int, to: Int, upNext: List<Int>): Pair<Int, Int>? {
    val moved = started.getOrNull(from) ?: return null
    val onto = started.getOrNull(to) ?: return null
    if (moved == onto || moved !in upNext || onto !in upNext) return null
    return moved to onto
}

/**
 * Whether a song in the queue can go into a playlist: a radio station, a podcast episode or an
 * audiobook chapter can't. Songs on this phone or your own server can, in a playlist here.
 */
internal fun keepsInPlaylist(id: String): Boolean =
    !id.startsWith("pod:") && !id.startsWith("book:") && !com.sonora.data.radio.Radio.isRadio(id)

/**
 * The queue's ⋯ menu: save the song playing and everything after it as a playlist, or clear Up
 * next. Clearing is for this device's own queue only, so it's left out while controlling another.
 */
@Composable
private fun QueueMenu(songs: List<Song>, canClear: Boolean, onClear: () -> Unit) {
    var open by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf<List<Song>?>(null) }
    val remote by com.sonora.data.connect.Connect.controlling.collectAsState()
    val clearable = canClear && remote == null
    if (songs.isEmpty() && !clearable) return
    Box {
        IconButton(onClick = { open = true }) {
            Icon(ImageVector.vectorResource(AppIcons.MoreVert), com.sonora.ui.theme.tr("Queue options"), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        androidx.compose.material3.DropdownMenu(open, { open = false }, shape = AppShapes.large) {
            if (songs.isNotEmpty()) androidx.compose.material3.DropdownMenuItem(
                text = { Text(com.sonora.ui.theme.tr("Save queue as playlist")) },
                leadingIcon = { Icon(ImageVector.vectorResource(AppIcons.PlaylistAdd), null) },
                onClick = { open = false; saving = songs },
            )
            if (clearable) androidx.compose.material3.DropdownMenuItem(
                text = { Text(com.sonora.ui.theme.tr("Clear Up next")) },
                leadingIcon = { Icon(ImageVector.vectorResource(AppIcons.DeleteSweep), null) },
                onClick = { open = false; onClear() },
            )
        }
    }
    saving?.let { these ->
        com.sonora.ui.components.AddAllToPlaylistDialog(these, onDismiss = { saving = null }, onDone = { saving = null })
    }
}

@Composable
private fun PaneLabel(text: String) {
    if (matteMetallicLook()) {
        Row(
            Modifier.padding(top = 6.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                Modifier
                    .width(16.dp)
                    .height(2.dp)
                    .background(SonoraColors.Silver.copy(alpha = 0.72f), CircleShape),
            )
            Text(
                text.uppercase(),
                style = MaterialTheme.typography.labelSmall.copy(
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = 1.4.sp,
                ),
                color = SonoraColors.Titanium,
            )
        }
    } else {
        Text(text, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp, bottom = 6.dp))
    }
}

@Composable
private fun QueueRow(song: Song, isCurrent: Boolean, isPlaying: Boolean, handle: Boolean, onClick: () -> Unit, onRemove: (() -> Unit)?) {
    val matte = matteMetallicLook()
    val rowShape = if (matte) AppShapes.medium else AppShapes.small
    val matteSurface = when {
        !matte -> Modifier
        isCurrent -> Modifier
            .background(SonoraColors.GunmetalRaised.copy(alpha = 0.78f), rowShape)
            .border(
                1.dp,
                Brush.verticalGradient(
                    0f to Color.White.copy(alpha = 0.22f),
                    1f to SonoraColors.AluminumBase.copy(alpha = 0.10f),
                ),
                rowShape,
            )
        else -> Modifier.drawBehind {
            drawLine(
                SonoraColors.SatinOutlineVariant.copy(alpha = 0.65f),
                androidx.compose.ui.geometry.Offset(0f, size.height),
                androidx.compose.ui.geometry.Offset(size.width, size.height),
                strokeWidth = 0.5.dp.toPx(),
            )
        }
    }
    Row(
        Modifier
            .fillMaxWidth()
            .height(QUEUE_ROW)
            .clip(rowShape)
            .then(matteSurface)
            .clickable(onClick = onClick)
            .padding(horizontal = if (matte && isCurrent) 8.dp else 0.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (handle) Icon(ImageVector.vectorResource(AppIcons.DragHandle), "Drag to reorder", Modifier.padding(end = 10.dp).size(22.dp), tint = if (matte) SonoraColors.Titanium else MaterialTheme.colorScheme.onSurfaceVariant)
        Box(Modifier.size(50.dp)) {
            Artwork(song.thumbnailUrl.artworkAt(ROW_ART_PX), Modifier.fillMaxHeight().width(50.dp), AppShapes.extraSmall)
        }
        Column(Modifier.weight(1f).padding(start = 14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (song.smartShuffle) {
                    Icon(ImageVector.vectorResource(AppIcons.AutoAwesome), "Added by smart shuffle", Modifier.padding(end = 6.dp).size(16.dp), tint = MaterialTheme.colorScheme.primary)
                }
                // Songs queued by hand stay next whatever is started; autoplay's come after everything.
                when (song.queueTier) {
                    com.sonora.data.model.QueueTier.USER ->
                        Icon(ImageVector.vectorResource(AppIcons.PlaylistAdd), "Queued by you", Modifier.padding(end = 6.dp).size(16.dp), tint = MaterialTheme.colorScheme.primary)
                    com.sonora.data.model.QueueTier.AUTOPLAY ->
                        Icon(ImageVector.vectorResource(AppIcons.AllInclusive), "Added by autoplay", Modifier.padding(end = 6.dp).size(16.dp), tint = if (matte) SonoraColors.Titanium else MaterialTheme.colorScheme.onSurfaceVariant)
                    com.sonora.data.model.QueueTier.CONTEXT -> Unit
                }
                Text(
                    song.title,
                    style = MaterialTheme.typography.bodyLarge,
                    fontWeight = FontWeight.SemiBold,
                    color = if (matte) SonoraColors.AluminumLight else androidx.compose.ui.graphics.Color.Unspecified,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                song.artist,
                style = MaterialTheme.typography.bodyMedium,
                color = if (matte) SonoraColors.TextSecondary else MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (isCurrent) NowPlayingBars(isPlaying, if (matte) SonoraColors.AluminumLight else MaterialTheme.colorScheme.onSurface, Modifier.padding(horizontal = 12.dp))
        if (onRemove != null) {
            IconButton(onClick = onRemove) { Icon(ImageVector.vectorResource(AppIcons.Close), "Remove from queue", tint = if (matte) SonoraColors.Titanium else MaterialTheme.colorScheme.onSurfaceVariant) }
        }
    }
}

/** The line being sung right now, under the title; tap to open the lyrics. */
@Composable
fun LyricPreview(
    lyrics: LyricsState, position: () -> Long, onOpen: () -> Unit, modifier: Modifier = Modifier,
    /** Apple Music's look: plain grey words while they're found, no pill. */
    plain: Boolean = false,
    playing: Boolean = true,
) {
    // The position function changes with the lyrics offset; read the latest.
    val pos by rememberUpdatedState(position)
    // While the lyrics are being found, say so where the line will be.
    if (lyrics is LyricsState.Loading) {
        if (plain) FindingTheWords(modifier.padding(vertical = 6.dp)) else SettingUpBadge(modifier)
        return
    }
    val synced = (lyrics as? LyricsState.Found)?.lyrics as? Lyrics.Synced ?: return
    val line by remember(synced) {
        derivedStateOf {
            val p = pos()
            synced.lines.lastOrNull { it.startMs <= p && it.text.isNotBlank() } ?: synced.lines.firstOrNull { it.text.isNotBlank() }
        }
    }
    val current = line ?: return
    // Like the lyrics page: the words light as they're sung (the whole line at
    // once where only lines are timed), and the line dims once it's been sung
    // through an instrumental break before the next.
    val next = remember(synced, current) { synced.lines.getOrNull(synced.lines.indexOf(current) + 1) }
    val resting by remember(current, next) {
        derivedStateOf {
            val p = pos()
            val sungTo = current.sungUntilMs()
            p < current.startMs || (next != null && next.startMs - sungTo >= 5_000 && p > sungTo + 600)
        }
    }
    val alpha by androidx.compose.animation.core.animateFloatAsState(if (resting) 0.5f else 1f, label = "previewRest")
    // Reduced motion keeps the line still and ellipsized, as it always was.
    val still = AppSettings.ui.collectAsState().value.reduceAnimation
    Row(modifier.clip(AppShapes.small).clickable(onClick = onOpen).padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        // Each new line flips in: up from below while the last one goes up and out.
        androidx.compose.animation.AnimatedContent(
            current,
            transitionSpec = {
                (androidx.compose.animation.slideInVertically(androidx.compose.animation.core.spring(dampingRatio = 0.9f, stiffness = 420f)) { it } + fadeIn(tween(240))) togetherWith
                        (androidx.compose.animation.slideOutVertically(tween(260)) { -it } + fadeOut(tween(200))) using
                        androidx.compose.animation.SizeTransform(clip = true)
            },
            label = "previewLine",
            modifier = Modifier.weight(1f, fill = false),
        ) { l ->
            if (still || !playing) {
                SungLine(l, pos, MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold), Modifier.graphicsLayer { this.alpha = alpha })
            } else {
                TrackingLine(l, pos, MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold), Modifier.graphicsLayer { this.alpha = alpha })
            }
        }
    }
}

/** How far into the room the sweep is kept while a long line slides: past the middle, so a little of what's coming stays in view. */
private const val SWEEP_KEEP_FRACTION = 0.62f

/** The sideways slide's follow time on a long line: a critically damped chase, so it trails the singing a little and never jumps. */
private const val SLIDE_FOLLOW_SEC = 0.32f

/** The follow time's budget as a share of the line's own span: a short line quickens the chase to the same share of itself, so the settle time fits inside the line however fast it is sung. */
private const val SLIDE_FOLLOW_SPAN_SHARE = 0.16f

/** A smoothstep of [x] clamped to 0..1: how a line-timed line's slide eases in and out. */
private fun smoothstep01(x: Float): Float {
    val t = x.coerceIn(0f, 1f)
    return t * t * (3f - 2f * t)
}

/**
 * The preview line where it's wider than its room: laid out whole instead of
 * ellipsized, and slid sideways as it's sung. The slide chases where the
 * singing has got to: the sweep's own front, kept a little past the middle
 * of the room, where the source timed the words; the line's own progress
 * through a smoothstep where it timed only the line. A critically damped
 * follow does the chasing, so the slide glides after a seek instead of
 * jumping, and the driver rests once it has settled instead of waking every
 * frame. While the line overflows, its ends dissolve, each following how
 * much of the line is hidden past it, so they ease in and out with the slide.
 * The chase aims where the singing will be one lag from now rather than
 * where it is: a damped follow trails a moving front by twice its follow
 * time, and on a fast line that trail used to swallow the line's tail
 * before it ever reached the room.
 */
@Composable
private fun TrackingLine(
    line: LyricLine,
    position: () -> Long,
    style: androidx.compose.ui.text.TextStyle,
    modifier: Modifier = Modifier,
) {
    val rtl = remember(line) { com.sonora.data.lyrics.readsRightToLeft(line) }
    val probe = remember(line) { SungLineProbe() }
    var full by remember(line) { mutableFloatStateOf(0f) }
    var room by remember { mutableFloatStateOf(0f) }
    val scroll = remember(line) { mutableFloatStateOf(0f) }
    val start = line.startMs
    val end = line.sungUntilMs()
    val karaoke = line.wordSynced && line.words.isNotEmpty()
    // This line's chase: the follow time budgeted as a share of the line's
    // own span, and the aim point one lag (twice the follow time) ahead of
    // the singing, which cancels the trail a damped chase keeps behind a
    // moving front.
    val followSec = minOf(SLIDE_FOLLOW_SEC, (end - start).coerceAtLeast(0L) / 1000f * SLIDE_FOLLOW_SPAN_SHARE).coerceAtLeast(0.08f)
    val leadMs = (2f * followSec * 1000f).toLong()

    // The slide's driver: one frame loop per line, chasing the target below.
    // It sleeps once it has settled: and while the song is paused, which
    // shows here as the position standing still: so an idle line costs
    // nothing, and a seek wakes it and is glided to, not jumped to.
    LaunchedEffect(line) {
        var value = 0f
        var velocity = 0f
        var placed = false
        var lastMs = -1L
        var lastPos = Long.MIN_VALUE
        while (true) {
            var settled = false
            var hasOverflow = false
            var posStill = false
            withFrameMillis { frameMs ->
                val dt = if (lastMs < 0L) 0.016f else ((frameMs - lastMs) / 1000f).coerceIn(0f, 0.064f)
                lastMs = frameMs
                val pos = position()
                posStill = pos == lastPos
                lastPos = pos
                val overflow = (full - room).coerceAtLeast(0f)
                hasOverflow = overflow > 0f
                val target = when {
                    overflow <= 0f || room <= 0f -> 0f
                    // The front's own place in the text, held at the keep
                    // fraction of the room from the end it's read from.
                    karaoke -> (probe.headAheadX - (if (rtl) 1f - SWEEP_KEEP_FRACTION else SWEEP_KEEP_FRACTION) * room).coerceIn(0f, overflow)
                    else -> {
                        val span = (end - start).toFloat()
                        val through = if (span <= 0f) {
                            if (pos >= start) 1f else 0f
                        } else {
                            (pos + leadMs - start) / span
                        }
                        // Nothing for the line's first tenth, the whole slide
                        // by eighty-five hundredths, eased at both ends.
                        val eased = smoothstep01((through - 0.1f) / 0.75f)
                        if (rtl) overflow * (1f - eased) else overflow * eased
                    }
                }
                if (!placed && full > 0f && room > 0f) {
                    // First measured frame: start where the song already is
                    // (the far end for a right-to-left line), never glide there.
                    value = target
                    velocity = 0f
                    placed = true
                    settled = true
                } else {
                    // The exact step of a critically damped spring over dt.
                    val omega = 1f / followSec
                    val y = value - target
                    val e = kotlin.math.exp(-omega * dt)
                    val tmp = (velocity + omega * y) * dt
                    value = target + (y + tmp) * e
                    velocity = (velocity - omega * tmp) * e
                    if (kotlin.math.abs(value - target) < 0.05f && kotlin.math.abs(velocity) < 1f) {
                        value = target
                        velocity = 0f
                        settled = true
                    }
                }
                if (value != scroll.floatValue) scroll.floatValue = value
            }
            if (settled && (!hasOverflow || posStill)) {
                lastMs = -1L
                delay(180)
            }
        }
    }

    Box(
        Modifier.fillMaxWidth().clipToBounds().onSizeChanged { room = it.width.toFloat() }
            .graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }
            .drawWithContent {
                drawContent()
                val overflow = full - room
                if (overflow > 0f && room > 0f) {
                    val fade = 28.dp.toPx()
                    val shift = scroll.floatValue
                    // Each end's dissolve follows how much of the line is hidden
                    // past it, read from the slide itself so the two never
                    // disagree: the end already sung through grows in over the
                    // first fade's worth of slide, the end still to come melts
                    // away as the tail arrives.
                    val left = (shift / fade).coerceIn(0f, 1f)
                    val right = ((overflow - shift) / fade).coerceIn(0f, 1f)
                    if (left > 0f) {
                        drawRect(
                            brush = androidx.compose.ui.graphics.Brush.horizontalGradient(
                                listOf(androidx.compose.ui.graphics.Color.Black.copy(alpha = left), androidx.compose.ui.graphics.Color.Transparent),
                                startX = 0f,
                                endX = fade,
                            ),
                            blendMode = androidx.compose.ui.graphics.BlendMode.DstOut,
                        )
                    }
                    if (right > 0f) {
                        drawRect(
                            brush = androidx.compose.ui.graphics.Brush.horizontalGradient(
                                listOf(androidx.compose.ui.graphics.Color.Transparent, androidx.compose.ui.graphics.Color.Black.copy(alpha = right)),
                                startX = size.width - fade,
                                endX = size.width,
                            ),
                            blendMode = androidx.compose.ui.graphics.BlendMode.DstOut,
                        )
                    }
                }
            },
    ) {
        SungLine(
            line, position, style,
            modifier
                // Measured without a width limit, so the line lays out whole;
                // the box above is its room, and only the room is reported on.
                .layout { measurable, constraints ->
                    val placeable = measurable.measure(constraints.copy(maxWidth = androidx.compose.ui.unit.Constraints.Infinity))
                    layout(minOf(placeable.width, constraints.maxWidth), placeable.height) { placeable.placeRelative(0, 0) }
                }
                .onSizeChanged { full = it.width.toFloat() }
                .graphicsLayer { translationX = -scroll.floatValue },
            probe = probe,
            probeLeadMs = leadMs,
        )
    }
}

/**
 * "Finding the words", while the lyrics are looked for: smaller and lighter
 * than the title and artist above, beside a lyrics mark, with a soft light
 * passing along it, so it reads as a passing state rather than more of the
 * song's details.
 */
@Composable
private fun FindingTheWords(modifier: Modifier = Modifier) {
    val ink = MaterialTheme.colorScheme.onSurface
    val still = AppSettings.ui.collectAsState().value.reduceAnimation
    val sweep = if (still) null else rememberInfiniteTransition(label = "finding").animateFloat(
        -1f, 2f, infiniteRepeatable(tween(1_800, easing = LinearEasing)), label = "findingSweep",
    )
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Icon(PlayerIcons.Lyrics, null, Modifier.size(16.dp), tint = ink.copy(alpha = 0.55f))
        Spacer(Modifier.width(8.dp))
        var width by remember { mutableFloatStateOf(1f) }
        val at = sweep?.value ?: 0.5f
        Text(
            "Finding the words…",
            Modifier.onSizeChanged { width = it.width.toFloat().coerceAtLeast(1f) },
            style = MaterialTheme.typography.labelLarge.copy(
                letterSpacing = 0.4.sp,
                fontStyle = androidx.compose.ui.text.font.FontStyle.Italic,
                // A band of light two thirds of the text wide, crossing it again and again.
                brush = if (still) androidx.compose.ui.graphics.SolidColor(ink.copy(alpha = 0.55f)) else Brush.horizontalGradient(
                    listOf(ink.copy(alpha = 0.42f), ink.copy(alpha = 0.95f), ink.copy(alpha = 0.42f)),
                    startX = at * width - width / 3f, endX = at * width + width / 3f,
                ),
            ),
        )
    }
}
