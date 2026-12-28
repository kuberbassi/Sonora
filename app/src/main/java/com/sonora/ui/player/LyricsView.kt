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

@Composable
fun LyricsView(
    state: LyricsState,
    position: () -> Long,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
    synced: Boolean = true,
    blur: Boolean = true,
    /** Long-press on a line: it's being sung now, so the song's lyrics move to match. */
    onSyncLine: ((Long) -> Unit)? = null,
    /** The song, for sharing its lines as a lyric card; no share button without it. */
    shareSong: com.sonora.data.model.Song? = null,
    /** The intent to play (true through a buffer stall), so the sync clock coasts rather than snapping back. */
    playing: () -> Boolean = { true },
    /** Rises on each seek or skip, so the sync clock takes those jumps cleanly. */
    seeks: () -> Long = { 0L },
    /** Follow the player's existing focus timer and touch-to-reveal controls. */
    controlsVisible: Boolean = true,
    /** For a lyric video: the Canvas or animated cover the player found, and the song's lyrics offset. */
    shareCanvas: String? = null,
    shareMotion: com.sonora.data.covers.AppleMotionArt.Motion? = null,
    shareOffsetMs: Long = 0,
    /** Told whether a swipe down on the lines is the player's, and where they are (see [LyricsReach]). */
    reach: LyricsReach? = null,
) {
    // The song and its lines as they were when sharing began, so a song
    // change while the sheet is open can't mix one song's words with another's.
    var sharing by remember { mutableStateOf<Pair<com.sonora.data.model.Song, List<String>>?>(null) }
    var shareStartAt by remember { mutableStateOf(-1) }
    // Synced lines picked for a lyric card, by index; picking starts with a
    // long press on a line (or the share button) and ends with Cancel or Share.
    val syncedLines = ((state as? LyricsState.Found)?.lyrics as? Lyrics.Synced)?.lines
    val selection = remember(syncedLines) { androidx.compose.runtime.mutableStateListOf<Int>() }
    // The picked lines handed to the card sheet, frozen when Share was pressed.
    var sharingPicked by remember { mutableStateOf<Pair<com.sonora.data.model.Song, List<String>>?>(null) }
    // The same lines with their timing, for a lyric video; null for plain lyrics.
    var sharingTimed by remember { mutableStateOf<List<com.sonora.data.lyrics.LyricLine>?>(null) }
    // The translate-and-romanize sheet, opened from the page's translate button.
    var textSheet by remember { mutableStateOf(false) }
    // Settings › Keep the screen on for lyrics is held by the player, which knows when the
    // lyrics are the page in view: this view stays built, out of sight, behind the cover.
    if (reach != null) DisposableEffect(reach) { onDispose { reach.bounds = null } }
    Box(modifier.then(if (reach != null) Modifier.onGloballyPositioned { reach.bounds = it.boundsInRoot() } else Modifier)) {
        when (state) {
            LyricsState.WaitingForDuration -> Box(Modifier.fillMaxSize(), Alignment.Center) {
                MessageState(ImageVector.vectorResource(AppIcons.Lyrics), "Waiting for track duration",
                    message = "Timed lyrics will load once the track's playback duration is available.")
            }
            is LyricsState.Loading -> Column(Modifier.padding(top = 20.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
                SettingUpBadge()
                listOf(0.8f, 0.6f, 0.9f, 0.5f, 0.7f).forEach {
                    Placeholder(Modifier.fillMaxWidth(it).height(28.dp), MaterialTheme.shapes.small)
                }
            }
            is LyricsState.NotFound -> Box(Modifier.fillMaxSize(), Alignment.Center) {
                MessageState(ImageVector.vectorResource(AppIcons.Lyrics), "No lyrics for this one", message = "None of your lyrics sources has this track yet. You can change them in Settings › Lyrics sources.")
            }
            is LyricsState.Found -> when (val lyrics = state.lyrics) {
                is Lyrics.Synced ->
                    if (synced) SyncedLyrics(
                        lyrics.lines, position, onSeek, blur, lyrics.source, onSyncLine, playing, seeks,
                        selection = selection.takeIf { shareSong != null },
                        onShareSelection = shareSong?.let { song ->
                            {
                                val pickedLines = selection.sorted().mapNotNull { lyrics.lines.getOrNull(it)?.takeIf { l -> l.text.isNotBlank() } }
                                val picked = pickedLines.map { it.text.trim() }
                                sharingTimed = pickedLines
                                if (picked.isNotEmpty()) sharingPicked = song to picked
                                selection.clear()
                            }
                        },
                        reach = reach,
                    )
                    else PlainLyrics(lyrics.lines.joinToString("\n") { it.text }, lyrics.source, note = null, reach = reach)
                is Lyrics.Plain -> PlainLyrics(lyrics.text, lyrics.source, reach = reach)
            }
        }
        val found = (state as? LyricsState.Found)?.lyrics
        if (found != null) {
            val haptics = com.sonora.ui.components.rememberHaptics()
            AnimatedVisibility(
                visible = controlsVisible,
                enter = fadeIn(tween(220)),
                exit = fadeOut(tween(360)),
                modifier = Modifier.align(Alignment.TopEnd).padding(top = 4.dp),
            ) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    // One sheet for the words themselves: romanized lines under another
                    // script, and a translation under every line.
                    val lyricsSettings = AppSettings.lyrics.collectAsState().value
                    LyricActionButton(ImageVector.vectorResource(AppIcons.Translate), "Translate or romanize lyrics", active = lyricsSettings.romanize || lyricsSettings.translateTo.isNotBlank()) {
                        haptics.tick()
                        textSheet = true
                    }
                    if (shareSong != null) {
                        // Lines with words in them (synced lyrics carry empty ones for the gaps), with
                        // their start times so the sheet can open on the line being sung.
                        val timed = remember(found) {
                            when (found) {
                                is Lyrics.Synced -> found.lines.filter { it.text.isNotBlank() }.map { it.text.trim() to it.startMs }
                                is Lyrics.Plain -> found.text.lines().map { it.trim() }.filter { it.isNotEmpty() }.map { it to -1L }
                            }
                        }
                        val lines = remember(timed) { timed.map { it.first } }
                        LyricActionButton(ImageVector.vectorResource(AppIcons.FormatQuote), "Share lyrics") {
                            haptics.tick()
                            val now = position()
                            if (found is Lyrics.Synced && synced) {
                                // Start picking on the page itself, from the line being sung.
                                selection.clear()
                                selection.add(found.lines.indexOfLast { it.startMs <= now }.coerceAtLeast(0))
                            } else {
                                shareStartAt = if (found is Lyrics.Synced) timed.indexOfLast { it.second <= now } else -1
                                sharingTimed = (found as? Lyrics.Synced)?.lines?.filter { it.text.isNotBlank() }?.takeIf { synced }
                                sharing = shareSong to lines
                            }
                        }
                    }
                }
            }
        }
        // The action row may hide while the sheet is open; keep the sheet independent.
        sharing?.let { (song, shared) ->
            com.sonora.ui.share.LyricCardSheet(
                song, shared, startAt = shareStartAt, onDismiss = { sharing = null },
                timed = sharingTimed, offsetMs = shareOffsetMs, canvasUrl = shareCanvas, motion = shareMotion,
            )
        }
        sharingPicked?.let { (song, picked) ->
            com.sonora.ui.share.LyricCardSheet(
                song, picked, startAt = 0, onDismiss = { sharingPicked = null }, pickable = false,
                timed = sharingTimed, offsetMs = shareOffsetMs, canvasUrl = shareCanvas, motion = shareMotion,
            )
        }
        if (textSheet && found != null) {
            val sheetLines = when (found) {
                is Lyrics.Synced -> found.lines.map { it.text }
                is Lyrics.Plain -> found.text.lines()
            }
            LyricsTextSheet(sheetLines, synced = found is Lyrics.Synced, onDismiss = { textSheet = false })
        }
    }
}

/**
 * The pill floating over the lyrics while lines are being picked for a card: a
 * close button, how many lines are picked (or what to do when none are), and
 * Share in the accent, lit once there's something to share.
 */
@Composable
internal fun SelectionBar(count: Int, onCancel: () -> Unit, onShare: () -> Unit, modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    val pill = AppShapes.extraLarge
    val ready = count > 0
    val shareFill by androidx.compose.animation.animateColorAsState(
        if (ready) scheme.primary else Color.White.copy(alpha = 0.12f), tween(220), label = "shareFill",
    )
    val shareInk by androidx.compose.animation.animateColorAsState(
        if (ready) scheme.onPrimary else Color.White.copy(alpha = 0.45f), tween(220), label = "shareInk",
    )
    Row(
        modifier
            .widthIn(max = 440.dp)
            .fillMaxWidth()
            .padding(horizontal = 16.dp)
            .shadow(24.dp, pill, clip = false, ambientColor = Color.Black.copy(alpha = 0.5f), spotColor = Color.Black.copy(alpha = 0.5f))
            .clip(pill)
            .background(com.sonora.ui.theme.SonoraColors.LyricsPillBg)
            .border(1.dp, androidx.compose.ui.graphics.Brush.verticalGradient(listOf(Color.White.copy(alpha = 0.18f), Color.White.copy(alpha = 0.04f))), pill)
            .padding(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(48.dp).clip(CircleShape).background(Color.White.copy(alpha = 0.10f)).clickable(onClick = onCancel),
            contentAlignment = Alignment.Center,
        ) { Icon(ImageVector.vectorResource(AppIcons.Close), com.sonora.ui.theme.tr("Cancel"), tint = Color.White, modifier = Modifier.size(22.dp)) }
        androidx.compose.animation.AnimatedContent(
            targetState = count,
            transitionSpec = {
                val up = targetState > initialState
                (androidx.compose.animation.slideInVertically { if (up) it / 2 else -it / 2 } + fadeIn(tween(180)))
                    .togetherWith(androidx.compose.animation.slideOutVertically { if (up) -it / 2 else it / 2 } + fadeOut(tween(140)))
            },
            label = "pickedCount",
            modifier = Modifier.weight(1f).padding(horizontal = 14.dp),
        ) { n ->
            Column {
                Text(
                    when (n) { 0 -> "Pick lines"; 1 -> "1 line selected"; else -> com.sonora.i18n.Tr.f("{0} lines selected", n) },
                    color = Color.White, style = MaterialTheme.typography.titleSmall,
                    fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, maxLines = 1,
                )
                Text(
                    if (n == 0) "Tap the lines to share" else "Tap a line again to leave it out",
                    color = Color.White.copy(alpha = 0.6f), style = MaterialTheme.typography.bodySmall, maxLines = 1,
                )
            }
        }
        Row(
            Modifier.height(48.dp).clip(CircleShape).background(shareFill)
                .clickable(enabled = ready, onClick = onShare).padding(horizontal = 20.dp),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(ImageVector.vectorResource(AppIcons.IosShare), null, tint = shareInk, modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
            Text(com.sonora.ui.theme.tr("Share"), color = shareInk, style = MaterialTheme.typography.titleSmall,
                fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold)
        }
    }
}

/** A round translucent button on the lyrics page (romanize, share). Tinted when its state is on. */
@Composable
private fun LyricActionButton(icon: ImageVector, description: String, active: Boolean = false, onClick: () -> Unit) {
    Box(
        Modifier.size(40.dp).clip(CircleShape)
            .background(if (active) MaterialTheme.colorScheme.primary.copy(alpha = 0.22f) else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.10f))
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, description, Modifier.size(20.dp), tint = if (active) MaterialTheme.colorScheme.primary else LocalContentColor.current)
    }
}

@Composable
private fun PlainLyrics(text: String, source: String, note: String? = "These lyrics aren't synced to the music.", reach: LyricsReach? = null) {
    val scroll = rememberScrollState()
    // Nothing to follow here: a swipe down is the player's once the words are back at their top.
    if (reach != null) DisposableEffect(reach, scroll) {
        reach.swipeDownIsPlayers = { !scroll.canScrollBackward }
        reach.atTop = { !scroll.canScrollBackward }
        onDispose { reach.reset() }
    }
    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(vertical = 24.dp)) {
        if (note != null) {
            Text(
                note,
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(bottom = 16.dp),
            )
        }
        val style = lyricsStyle()
        val romanize = AppSettings.lyrics.collectAsState().value.romanize
        val romanized by androidx.compose.runtime.produceState<List<String?>>(emptyList(), text, romanize) {
            if (!romanize) { value = emptyList(); return@produceState }
            val texts = text.lines()
            value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { Romanizer.lines(texts) }
            // Japanese with kanji: the offline reading first, then the full one when it arrives.
            if (com.sonora.data.lyrics.JapaneseReadings.wanted(texts)) {
                com.sonora.data.lyrics.JapaneseReadings.lines(texts)?.let { read -> value = read.mapIndexed { i, r -> r ?: value.getOrNull(i) } }
            }
        }
        val translateTo = AppSettings.lyrics.collectAsState().value.translateTo
        val translated by androidx.compose.runtime.produceState<List<String?>>(emptyList(), text, translateTo) {
            if (translateTo.isBlank()) { value = emptyList(); return@produceState }
            value = com.sonora.data.lyrics.LyricsTranslator.translate(text.lines(), translateTo).getOrDefault(emptyList())
        }
        val dimmed = MaterialTheme.colorScheme.onSurfaceVariant
        val shown = remember(text, romanized, translated, dimmed) {
            if (romanized.none { it != null } && translated.none { it != null }) AnnotatedString(text) else buildAnnotatedString {
                text.lines().forEachIndexed { i, line ->
                    if (i > 0) append("\n")
                    append(line)
                    romanized.getOrNull(i)?.let { r ->
                        append("\n")
                        withStyle(SpanStyle(color = dimmed, fontSize = style.fontSize * 0.5f)) { append(r) }
                    }
                    translated.getOrNull(i)?.let { t ->
                        append("\n")
                        val spacing = if (tightTrackingFits(t)) style.letterSpacing * 0.55f else 0.sp
                        withStyle(SpanStyle(color = dimmed, fontSize = style.fontSize * 0.55f, letterSpacing = spacing)) { append(t) }
                    }
                }
            }
        }
        Text(
            shown,
            Modifier.fillMaxWidth(),
            style = style.copy(fontSize = style.fontSize * 0.8f, lineHeight = style.lineHeight * 0.85f)
                .let { if (tightTrackingFits(text)) it else it.copy(letterSpacing = 0.sp) },
        )
        Credit(source)
    }
}

/**
 * Line-by-line lyrics that follow the music. The current line brightens and
 * grows as it's reached and its words fill with a soft-edged light as they're
 * sung; the rest are dimmed, slightly smaller and (on Android 12+) softly
 * blurred by distance. The list follows on a spring that holds the current line
 * at the same place near the top, the lines below trailing it in a soft wave.
 * Scrolling by hand pauses that for a few seconds; tapping a line jumps the
 * song there.
 */
@Composable
private fun SyncedLyrics(
    lines: List<LyricLine>,
    position: () -> Long,
    onSeek: (Long) -> Unit,
    blur: Boolean,
    source: String,
    onSyncLine: ((Long) -> Unit)? = null,
    playing: () -> Boolean = { true },
    seeks: () -> Long = { 0L },
    /** Lines picked for a lyric card, by index; null where there's no song to share. */
    selection: androidx.compose.runtime.snapshots.SnapshotStateList<Int>? = null,
    onShareSelection: (() -> Unit)? = null,
    reach: LyricsReach? = null,
) {
    val ui by AppSettings.ui.collectAsState()
    val reduced = ui.reduceAnimation || !android.animation.ValueAnimator.areAnimatorsEnabled()
    val animation = if (reduced) LyricsAnimation.MINIMAL else ui.lyricsAnimation
    val listState = rememberLazyListState()
    val selecting = selection?.isNotEmpty() == true
    val haptics = com.sonora.ui.components.rememberHaptics()
    androidx.activity.compose.BackHandler(enabled = selecting) { selection?.clear() }
    val romanize = AppSettings.lyrics.collectAsState().value.romanize
    val romanized by androidx.compose.runtime.produceState<List<String?>>(emptyList(), lines, romanize) {
        if (!romanize) { value = emptyList(); return@produceState }
        val texts = lines.map { it.text }
        value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { Romanizer.lines(texts) }
        // Japanese with kanji: the offline reading first, then the full one when it arrives.
        if (com.sonora.data.lyrics.JapaneseReadings.wanted(texts)) {
            com.sonora.data.lyrics.JapaneseReadings.lines(texts)?.let { read -> value = read.mapIndexed { i, r -> r ?: value.getOrNull(i) } }
        }
    }
    // A translation under every line, fetched once and kept by the translator.
    val translateTo = AppSettings.lyrics.collectAsState().value.translateTo
    val translated by androidx.compose.runtime.produceState<List<String?>>(emptyList(), lines, translateTo) {
        if (translateTo.isBlank()) { value = emptyList(); return@produceState }
        value = com.sonora.data.lyrics.LyricsTranslator.translate(lines.map { it.text }, translateTo).getOrDefault(emptyList())
    }
    // Two singers trade lines: the second voice's sit on the other side.
    val duet = remember(lines) { lines.any { it.voice == VOICE_SECOND } }
    // The playhead, advanced on every frame and steered by the player's readings: it never
    // moves the words back without an announced seek, coasts through a buffer stall, and
    // restarts for each new set of lines (a new song). Only drawing and a few derived
    // states read it, so the list itself doesn't recompose as it runs.
    val clock = rememberLyricsClock(position, playing, seeks, trackKey = lines)
    // The lines with instrumental breaks folded in: a long stretch with no
    // singing becomes a row of breathing dots, so the last sung line doesn't
    // sit lit through a passage with no vocals.
    val rows = remember(lines) { buildLyricRows(lines) }
    val starts = remember(rows) { LongArray(rows.size) { rows[it].startMs } }
    // A line lights a moment before its timestamp, so it's there as the singer
    // starts it; a gap's dots take over the moment the singing stops.
    val activeRow by remember(starts) { derivedStateOf { lastStartedBy(starts, clock() + LINE_LEAD_MS) } }
    // The line the view is centred on, whether a line or the gap after it is lit.
    val activeLine by remember(rows) { derivedStateOf { (rows.getOrNull(activeRow) as? LyricRow.Line)?.index ?: (rows.getOrNull(activeRow) as? LyricRow.Gap)?.gap?.afterIndex ?: -1 } }
    // Where the list is heading: the row about to light, from a moment before it does, so
    // the move is mostly made as the line lights. Read by the follow loop only, never here.
    val leadRow = remember(starts) { derivedStateOf { lastStartedBy(starts, clock() + LINE_LEAD_MS + SCROLL_LEAD_MS) } }
    var following by remember { mutableStateOf(true) }
    val trail = remember(rows) { ScrollTrail() }

    // A drag means the listener wants to look around. Watching drags rather
    // than any scrolling tells theirs from the follow below, even when a drag
    // cuts into a move that's under way.
    LaunchedEffect(listState) {
        listState.interactionSource.interactions.collect { if (it is DragInteraction.Start) following = false }
    }
    // While lines are being picked the list holds still under the finger.
    LaunchedEffect(selecting) { if (selecting) following = false }
    LaunchedEffect(following, listState.isScrollInProgress, selecting) {
        if (!following && !listState.isScrollInProgress && !selecting) {
            delay(RESUME_FOLLOW_MS)
            following = true
        }
    }
    // A swipe down is the player's (it closes) while the lines follow the song; once someone
    // has dragged them away to look through, it takes them back until they follow again or
    // are at their top. Never while lines are being picked: the list holds them.
    if (reach != null) DisposableEffect(reach, listState, selection) {
        reach.swipeDownIsPlayers = { selection?.isNotEmpty() != true && (following || !listState.canScrollBackward) }
        reach.atTop = { selection?.isNotEmpty() != true && !listState.canScrollBackward }
        onDispose { reach.reset() }
    }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        // The current line sits near the top, leaving room for just the line before it.
        val anchor = maxHeight * LINE_ANCHOR
        val density = androidx.compose.ui.platform.LocalDensity.current
        val approach by rememberUpdatedState(with(density) { (maxHeight * APPROACH_SHARE).toPx() })
        val pitch = with(density) { TRAIL_PITCH.toPx() }
        val isFollowing by rememberUpdatedState(following)
        LaunchedEffect(listState, trail, reduced) {
            // +1 for the intro item ahead of the first line.
            followLyrics(listState, trail, target = { (leadRow.value + 1).coerceAtLeast(0) }, following = { isFollowing }, reduced = reduced, approachPx = { approach })
        }

        LazyColumn(
            state = listState,
            contentPadding = PaddingValues(top = anchor, bottom = maxHeight * 0.6f, start = SIDE_BLEED, end = SIDE_BLEED),
            // Drawn SIDE_BLEED wider than the room it's given on each side, the lines held back
            // by as much: the faded edges are drawn into a layer the list's size, and at the
            // list's own width a blurred line and the sung line's glow were cut off in a straight
            // edge down the left, which showed as a shadow. The lines sit where they did.
            modifier = Modifier
                .layout { measurable, constraints ->
                    val bleed = SIDE_BLEED.roundToPx()
                    val p = measurable.measure(constraints.copy(
                        minWidth = constraints.minWidth + bleed * 2,
                        maxWidth = if (constraints.hasBoundedWidth) constraints.maxWidth + bleed * 2 else constraints.maxWidth,
                    ))
                    layout((p.width - bleed * 2).coerceAtLeast(0), p.height) { p.place(-bleed, 0) }
                }
                .fillMaxSize()
                .softEdges(top = EDGE_FADE_TOP, bottom = EDGE_FADE_BOTTOM),
        ) {
            item(key = "intro") {
                val firstStart = lines.firstOrNull()?.startMs ?: 0L
                val waiting by remember(firstStart) { derivedStateOf { firstStart > 2_500 && clock() < firstStart - 300 } }
                IntroDots(visible = waiting, still = reduced)
            }
            itemsIndexed(rows, key = { _, row -> row.key }) { r, row ->
                Box(
                    Modifier.graphicsLayer {
                        // The rows below the one at the anchor follow the list a little late, each
                        // later than the one above, so the lines move as a soft wave: the gaps open
                        // as the list sets off and close as it lands. Read while drawing only.
                        translationY = if (reduced) 0f else trail.offsetOf(listState, r + 1, pitch)
                    },
                ) {
                    when (row) {
                        is LyricRow.Line -> {
                            val i = row.index
                            val line = row.line
                            val picked = selection?.contains(i)
                            LyricLineView(
                                line = line,
                                distance = i - activeLine,
                                isActive = r == activeRow && !selecting,
                                animation = animation,
                                blurEnabled = blur && following && !ui.liteMode,
                                position = clock,
                                romanized = romanized.getOrNull(i),
                                translated = translated.getOrNull(i),
                                duet = duet,
                                selected = if (selecting) picked == true else null,
                                onClick = {
                                    if (selecting && selection != null) {
                                        // Tap to add or drop a line, up to the card's limit.
                                        when {
                                            i in selection -> selection.remove(i)
                                            selection.size < com.sonora.ui.share.LyricCard.MAX_LINES -> selection.add(i)
                                            else -> { haptics.pattern(com.sonora.ui.components.Haptics.Pattern.OFF); return@LyricLineView }
                                        }
                                        haptics.tick()
                                    } else {
                                        onSeek(line.startMs)
                                        following = true
                                    }
                                },
                                // A long press starts picking lines to share; without a song to
                                // share, it lines the lyrics up with this line as before.
                                onLongClick = when {
                                    selection != null -> { { if (!selecting) { haptics.press(); selection.add(i) } } }
                                    onSyncLine != null -> { { onSyncLine(line.startMs); following = true } }
                                    else -> null
                                },
                            )
                        }
                        is LyricRow.Gap -> GapDots(
                            visible = r == activeRow,
                            still = reduced,
                            progress = { ((clock() - row.gap.startMs).toFloat() / (row.gap.endMs - row.gap.startMs)).coerceIn(0f, 1f) },
                        )
                    }
                }
            }
            item(key = "credit") { Credit(source) }
        }

        AnimatedVisibility(
            visible = !following && !selecting,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 8.dp),
        ) {
            AssistChip(
                onClick = { following = true },
                label = { Text("Back to the music") },
                leadingIcon = { Icon(ImageVector.vectorResource(AppIcons.Sync), null, Modifier.size(18.dp)) },
                colors = AssistChipDefaults.assistChipColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHighest),
            )
        }
        AnimatedVisibility(
            visible = selecting,
            enter = fadeIn() + androidx.compose.animation.slideInVertically { it },
            exit = fadeOut() + androidx.compose.animation.slideOutVertically { it },
            modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 12.dp),
        ) {
            SelectionBar(
                count = selection?.size ?: 0,
                onCancel = { haptics.tick(); selection?.clear(); following = true },
                onShare = { haptics.press(); onShareSelection?.invoke(); following = true },
            )
        }
    }
}

/** The last of [starts] at or before [ms], or -1 before the first. A plain loop: it runs on every frame and allocates nothing. */
internal fun lastStartedBy(starts: LongArray, ms: Long): Int {
    var found = -1
    for (i in starts.indices) if (starts[i] <= ms) found = i
    return found
}

/**
 * Lines thin out toward the list's top and bottom edges instead of being cut
 * off along a hard line there: the list is drawn into its own layer and
 * faded out over [top] and [bottom] with a gradient mask.
 */
private fun Modifier.softEdges(top: androidx.compose.ui.unit.Dp, bottom: androidx.compose.ui.unit.Dp): Modifier =
    graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }
        .drawWithContent {
            drawContent()
            val h = size.height
            if (h <= 0f) return@drawWithContent
            val t = (top.toPx() / h).coerceIn(0f, 0.5f)
            val b = (bottom.toPx() / h).coerceIn(0f, 0.5f)
            drawRect(
                androidx.compose.ui.graphics.Brush.verticalGradient(
                    0f to Color.Transparent, t to Color.Black, (1f - b) to Color.Black, 1f to Color.Transparent,
                ),
                blendMode = androidx.compose.ui.graphics.BlendMode.DstIn,
            )
        }

/** How far a line's blur and glow may spread past the lyrics' sides. */
internal val SIDE_BLEED = 24.dp
private val EDGE_FADE_TOP = 18.dp
private val EDGE_FADE_BOTTOM = 96.dp

/** Where [index] sits from the anchor in px (positive below it), or NaN when it isn't laid out. */
private fun distanceTo(state: LazyListState, index: Int): Float {
    val items = state.layoutInfo.visibleItemsInfo
    if (items.isEmpty()) return Float.NaN
    val k = index - items[0].index
    val item = items.getOrNull(k)?.takeIf { it.index == index } ?: items.firstOrNull { it.index == index } ?: return Float.NaN
    return item.offset.toFloat()
}

/**
 * Keeps the row [target] gives at the anchor while [following] holds, on a critically
 * damped spring ([followSpring]): it sets off softly, lands without overshoot, and when
 * the target moves on mid-flight (fast lines) it carries its speed into the new move
 * instead of stopping and starting again. Each frame aims at where the row actually is,
 * so a row changing height mid-move (a break folding away, a translation arriving)
 * can't leave it short. A target off screen (a seek, a long scroll away) is brought
 * within reach at once and glided the rest of the way; with motion reduced, it's
 * straight there. Every px it scrolls goes into [trail], for the rows' wave.
 */
private suspend fun followLyrics(
    state: LazyListState,
    trail: ScrollTrail,
    target: () -> Int,
    following: () -> Boolean,
    reduced: Boolean,
    approachPx: () -> Float,
) {
    var velocity = 0f
    val step = FloatArray(2)
    // A target the list can't bring to the anchor (it ran out of list, or has no room to
    // show it) isn't chased again until the target or the following changes.
    var blocked = -1
    var blockedIn = androidx.compose.ui.unit.IntSize.Zero
    // The page opening part way through a song is put on its line at once.
    snapshotFlow { state.layoutInfo.totalItemsCount > 0 }.first { it }
    // Moves are made at the start of a frame: woken by a layout change, this can be
    // resumed in the middle of a measure pass, where the list can't be moved.
    withFrameNanos { }
    if (distanceTo(state, target()).isNaN()) state.scrollToItem(target())
    while (true) {
        snapshotFlow {
            if (!following() || state.layoutInfo.viewportSize != blockedIn) blocked = -1
            val index = target()
            // Offsets are whole pixels: a pixel's difference is already in place.
            following() && index != blocked && distanceTo(state, index).let { it.isNaN() || abs(it) > 1f }
        }.first { it }
        withFrameNanos { }
        val index = target()
        try {
            if (reduced) {
                state.scrollToItem(index)
                if (distanceTo(state, index).let { it.isNaN() || abs(it) > 1f }) { blocked = index; blockedIn = state.layoutInfo.viewportSize }
                continue
            }
            if (distanceTo(state, index).isNaN()) {
                val below = index > (state.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: -1)
                state.scrollToItem(index)
                state.scrollBy(if (below) -approachPx() else approachPx())
                velocity = 0f
                trail.clear()
            }
            state.scroll {
                var last = withFrameNanos { it }
                while (following()) {
                    val now = withFrameNanos { it }
                    val dt = ((now - last) / 1e9f).coerceIn(0f, MAX_STEP_S)
                    last = now
                    val goal = target()
                    val error = distanceTo(state, goal)
                    // Still not laid out right after being scrolled to: the list has no room
                    // to show it (folded away, no height). Wait for something to change.
                    if (error.isNaN()) { blocked = goal; blockedIn = state.layoutInfo.viewportSize; break }
                    followSpring(error, velocity, dt, FOLLOW_OMEGA, step)
                    val want = error - step[0]
                    val got = scrollBy(want)
                    trail.record(now, got)
                    if (abs(got - want) > 0.5f) { velocity = 0f; blocked = goal; blockedIn = state.layoutInfo.viewportSize; break }
                    velocity = step[1]
                    if (abs(step[0]) < 0.5f && abs(velocity) < 6f) {
                        scrollBy(step[0])
                        velocity = 0f
                        break
                    }
                }
            }
        } catch (e: kotlin.coroutines.cancellation.CancellationException) {
            // A drag took the list over; this coroutine itself carries on unless it was cancelled.
            kotlin.coroutines.coroutineContext.ensureActive()
            velocity = 0f
            // Let the drag that took over be seen before looking again.
            withFrameNanos { }
        }
        // The rows behind catch up.
        while (!trail.settled()) trail.tick(withFrameNanos { it })
    }
}

/**
 * One frame of a critically damped spring pulling [error] (px from the anchor) to 0:
 * writes the new error and its rate of change ([velocity], px/s) into [out]. Solved
 * exactly rather than stepped, so a long frame can't make it overshoot or jitter.
 */
internal fun followSpring(error: Float, velocity: Float, dtS: Float, omega: Float, out: FloatArray) {
    val decay = kotlin.math.exp(-omega * dtS)
    val c = velocity + omega * error
    out[0] = (error + c * dtS) * decay
    out[1] = (velocity - omega * c * dtS) * decay
}

/**
 * How far the list has moved by itself lately, frame by frame, so a row can be drawn
 * where the list had it a few milliseconds ago: [offsetOf] is the soft wave the rows
 * follow in. Only the follow's own moves are recorded, never the listener's scrolling.
 * A fixed ring of frames; nothing is allocated as it runs.
 */
internal class ScrollTrail(private val capacity: Int = 128) {
    private val at = LongArray(capacity)
    private val moved = FloatArray(capacity)
    private var newest = -1
    private var size = 0
    private var total = 0f
    private var lastMoveNs = 0L
    private var hasMoved = false

    /** The latest frame recorded; each row's layer reads it, so it's redrawn as the wave moves. */
    val frame = androidx.compose.runtime.mutableLongStateOf(0L)

    /** The list moved [deltaPx] (positive: the words went up) in the frame at [nowNs]. */
    fun record(nowNs: Long, deltaPx: Float) {
        total += deltaPx
        if (deltaPx != 0f) { lastMoveNs = nowNs; hasMoved = true }
        push(nowNs)
    }

    /** A frame in which the list didn't move. */
    fun tick(nowNs: Long) = push(nowNs)

    /** Forget the wave at once (the list jumped). */
    fun clear() {
        size = 0
        newest = -1
        hasMoved = false
        frame.longValue = frame.longValue + 1
    }

    /** Whether every row has caught up: nothing has moved for longer than the latest row lags. */
    fun settled(): Boolean = !hasMoved || size == 0 || at[newest] - lastMoveNs > (TRAIL_STEP_MS * TRAIL_ROWS * 1e6f).toLong() + 16_000_000L

    /** How far behind the list a row [delayMs] late is drawn now, in px (positive: below). */
    fun lag(delayMs: Float): Float {
        if (size == 0 || delayMs <= 0f) return 0f
        return total - movedAt(at[newest] - (delayMs * 1e6f).toLong())
    }

    /**
     * The wave's offset for item [index] of [state]: rows at or above the anchor move with
     * the list, each row's pitch below it lags [TRAIL_STEP_MS] more, up to [TRAIL_ROWS].
     * Only ever downward, so lines never close up on one another.
     */
    fun offsetOf(state: LazyListState, index: Int, pitchPx: Float): Float {
        frame.longValue
        if (size == 0) return 0f
        val y = distanceTo(state, index)
        if (y.isNaN() || y <= 0f) return 0f
        return lag((y / pitchPx).coerceAtMost(TRAIL_ROWS.toFloat()) * TRAIL_STEP_MS).coerceAtLeast(0f)
    }

    private fun push(nowNs: Long) {
        newest = (newest + 1) % capacity
        at[newest] = nowNs
        moved[newest] = total
        if (size < capacity) size++
        frame.longValue = nowNs
    }

    private fun movedAt(t: Long): Float {
        var i = newest
        for (n in 1 until size) {
            val older = (i - 1 + capacity) % capacity
            if (at[older] <= t) {
                val span = (at[i] - at[older]).toFloat()
                if (span <= 0f) return moved[i]
                return moved[older] + (moved[i] - moved[older]) * ((t - at[older]) / span)
            }
            i = older
        }
        return moved[i]
    }
}

/** How quickly the list follows (rad/s): about 0.3 s to cover nine tenths of a move, settled by half a second. */
private const val FOLLOW_OMEGA = 13f
/** The list sets off for the next line this long before it lights… */
private const val SCROLL_LEAD_MS = 220L
/** A frame longer than this (a hitch) is taken as this long, so the list doesn't leap. */
private const val MAX_STEP_S = 0.05f
/** A target off screen is put this share of the height from the anchor, and glided the rest. */
private const val APPROACH_SHARE = 0.32f
/** Each row's pitch below the anchor lags this much more… */
private const val TRAIL_STEP_MS = 26f
/** …for this many rows; the rest move with the last of them. */
private const val TRAIL_ROWS = 4
/** The height counted as one row for the wave. */
private val TRAIL_PITCH = 64.dp

/** One row of the synced list: a sung line, or the instrumental break after one. */
internal sealed interface LyricRow {
    val startMs: Long
    /** When its singing (or its break) ends; at or before [startMs] when the source doesn't say. */
    val endMs: Long
    val key: String

    class Line(val index: Int, val line: LyricLine) : LyricRow {
        override val startMs get() = line.startMs
        override val endMs get() = line.endMs
        override val key get() = "$index:${line.startMs}"
    }

    class Gap(val gap: LyricGap) : LyricRow {
        override val startMs get() = gap.startMs
        override val endMs get() = gap.endMs
        override val key get() = "gap:${gap.afterIndex}:${gap.startMs}"
    }
}
