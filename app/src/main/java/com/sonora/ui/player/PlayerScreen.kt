package com.sonora.ui.player

import com.sonora.ui.theme.AppShapes

import com.sonora.ui.components.tipAnchor
import com.sonora.data.connect.meant
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.layout.onSizeChanged
import android.content.ClipData
import android.content.res.Configuration
import android.content.ClipboardManager
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.foundation.layout.statusBarsIgnoringVisibility
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.systemBarsIgnoringVisibility
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import com.sonora.ui.theme.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import com.sonora.ui.theme.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.zIndex
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import com.sonora.data.LogExport
import com.sonora.data.covers.AlbumCovers
import com.sonora.data.library.LibraryStore
import com.sonora.data.model.ROW_ART_PX
import com.sonora.data.model.Song
import com.sonora.data.model.artworkAt
import com.sonora.data.settings.AppSettings
import com.sonora.data.settings.InterfaceSettings
import com.sonora.data.settings.PlayerStyle
import com.sonora.data.settings.RemixPreset
import com.sonora.data.settings.SoundSettings
import com.sonora.data.settings.ThemeSettings
import com.sonora.data.together.Together
import com.sonora.playback.AudioFormatInfo
import com.sonora.playback.PlaybackRequests
import com.sonora.ui.LyricsState
import com.sonora.ui.PlayerViewModel
import com.sonora.ui.components.Artwork
import com.sonora.ui.components.FloatingDialog
import com.sonora.ui.components.LocalBackdrop
import com.sonora.ui.components.LocalHazeState
import com.sonora.ui.components.LocalSongMenu
import com.sonora.ui.components.MarqueeText
import com.sonora.ui.components.MenuRow
import com.sonora.ui.components.SheetButton
import com.sonora.ui.components.SongMenuSheet
import com.sonora.ui.components.glass
import com.sonora.ui.theme.PlayerTheme
import com.sonora.ui.theme.rememberArtworkSeed
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.components.posterGlass

/** The playback position, refreshed every frame while playing and the caller is on screen (MediaController extrapolates between updates, so this is sm... */
@Composable
fun rememberPlaybackPosition(vm: PlayerViewModel): () -> Long {
    val position = remember { mutableLongStateOf(vm.positionMs()) }
    LaunchedEffect(vm) {
        while (true) {
            if (vm.isPlaying.value) withFrameMillis { } else { com.sonora.playback.AppOnScreen.awaitShown(); delay(250) }
            // Through a quality switch, where the song is heard rather than the main player's stalled reading.
            position.longValue =
                if (com.sonora.data.connect.Connect.controlling.value != null) vm.positionMs()
                else com.sonora.playback.PlaybackRequests.soundingPosition?.invoke()
                    ?: vm.positionMs()
        }
    }
    return remember(position) { { position.longValue } }
}

/** Everything the full player shows, so it can be drawn without a live player. */
data class PlayerUiState(
    val song: Song,
    val isPlaying: Boolean,
    val isSounding: Boolean,
    val isBuffering: Boolean,
    val hasNext: Boolean,
    val shuffle: Boolean,
    val repeatMode: Int,
    val durationMs: Long,
    val lyrics: LyricsState,
    val queue: List<Song>,
    val currentIndex: Int,
    val upNext: List<Int>,
    val sound: SoundSettings,
    val theme: ThemeSettings,
    val ui: InterfaceSettings = InterfaceSettings(),
    /** "Playing from" label: an album, a playlist, Search… */
    val source: String? = null,
    val audioFormat: AudioFormatInfo? = null,
    /** Off, shuffle or smart shuffle, for the shuffle button. [shuffle] is the player's own shuffle order. */
    val shuffleMode: com.sonora.playback.ShuffleMode = if (shuffle) com.sonora.playback.ShuffleMode.ON else com.sonora.playback.ShuffleMode.OFF,
    /** The queue came from a playlist or album, so the shuffle button offers smart shuffle. */
    val smartShuffleAvailable: Boolean = false,
    /** Apple's animated cover for the song, to loop in its cover. */
    val coverVideo: com.sonora.data.covers.AppleMotionArt.Motion? = null,
    /** Spotify's Canvas for the song, to loop behind the player. */
    val canvasVideo: String? = null,
    val loadingMessage: String? = null,
    /** The playing song is showing its music video in the cover's place. */
    val videoMode: Boolean = false,
    /** The playing song has a music video it can switch to. */
    val videoAvailable: Boolean = false,
)

class PlayerActions(
    val togglePlay: () -> Unit,
    val next: () -> Unit,
    val previous: () -> Unit,
    val toggleShuffle: () -> Unit,
    val cycleRepeat: () -> Unit,
    val seekTo: (Long) -> Unit,
    val playIndex: (Int) -> Unit,
    val removeIndex: (Int) -> Unit,
    val collapse: () -> Unit,
    val moveIndex: (Int, Int) -> Unit = { _, _ -> },
    val openTogether: () -> Unit = {},
    val openEqualizer: () -> Unit = {},
    /** Settings › Your devices (Connect). */
    val openDevices: () -> Unit = {},
    /** Switches the playing song between its audio stream and its music video. */
    val setVideoMode: (Boolean) -> Unit = {},
    /** Sends the music video into a small window over other apps; null where the phone doesn't allow it. */
    val pictureInPicture: (() -> Unit)? = null,
    /** Empties Up next on this device. */
    val clearUpNext: () -> Unit = {},
)

@Composable
fun PlayerScreen(
    vm: PlayerViewModel,
    onCollapse: () -> Unit,
    /** True while the player sits fully open, not being dragged down. */
    onCovering: (Boolean) -> Unit = {},
    onTogether: () -> Unit = {},
    onEqualizer: () -> Unit = {},
    onDevices: () -> Unit = {},
    /** Docked beside the page on a large screen; see [PlayerLayout]. */
    docked: Boolean = false,
) {
    val song by vm.currentSong.collectAsState()
    val current = song ?: return
    val theme by AppSettings.theme.collectAsState()
    val sound by AppSettings.sound.collectAsState()
    val isPlaying by vm.isPlaying.collectAsState()
    val isSounding by vm.isSounding.collectAsState()
    val isBuffering by vm.isBuffering.collectAsState()
    val loadingMessage by vm.loadingMessage.collectAsState()
    val hasNext by vm.hasNext.collectAsState()
    val shuffle by vm.shuffleEnabled.collectAsState()
    val shuffleMode by vm.shuffleMode.collectAsState()
    val smartShuffleAvailable by vm.smartShuffleAvailable.collectAsState()
    val repeat by vm.repeatMode.collectAsState()
    val duration by vm.durationMs.collectAsState()
    val lyrics by vm.lyrics.collectAsState()
    val queue by vm.queue.collectAsState()
    val currentIndex by vm.currentIndex.collectAsState()
    val upNext by vm.upNext.collectAsState()
    val settingsUi by AppSettings.ui.collectAsState()
    // With the system's animations removed, the player holds still as with Reduce animation:
    // its backdrops, covers and designs move on loops of their own, which the system's
    // setting doesn't reach.
    val stillSystem = com.sonora.ui.components.systemAnimationsRemoved()
    val ui = remember(settingsUi, stillSystem) { if (stillSystem && !settingsUi.reduceAnimation) settingsUi.copy(reduceAnimation = true) else settingsUi }
    val shown = current
    val source by vm.source.collectAsState()
    val audioFormat by vm.audioFormat.collectAsState()
    val coverVideo by vm.coverVideo.collectAsState()
    val canvasVideo by vm.canvasVideo.collectAsState()
    val videoMode by vm.videoMode.collectAsState()
    val videoAvailable by vm.videoAvailable.collectAsState()
    // Picture-in-picture, where the phone has it and it isn't turned off for the app.
    val pipAllowed by PictureInPicture.allowed.collectAsState()
    val pipActive by PictureInPicture.active.collectAsState()
    val pipHost = LocalContext.current.hostActivity() as? PipHost
    val actions = remember(vm, onCollapse, pipAllowed, pipHost) {
        PlayerActions(
            togglePlay = vm::togglePlayPause,
            next = vm::skipNext,
            previous = vm::skipPrevious,
            toggleShuffle = { vm.cycleShuffle() },
            cycleRepeat = vm::cycleRepeatMode,
            seekTo = vm::seekTo,
            playIndex = vm::playQueueItem,
            removeIndex = vm::removeQueueItem,
            collapse = onCollapse,
            moveIndex = vm::moveQueueItem,
            openTogether = onTogether,
            openEqualizer = onEqualizer,
            openDevices = onDevices,
            setVideoMode = vm::setVideoMode,
            pictureInPicture = if (pipAllowed && pipHost != null) ({ pipHost.enterPictureInPicture(); Unit }) else null,
            clearUpNext = vm::clearUpNext,
        )
    }
    // One output for the picture wherever it shows, the player, full screen or the small
    // window over other apps; see VideoOutput.
    val videoOutput = rememberVideoOutput(vm.player)
    DisposableEffect(videoOutput) {
        PictureInPicture.output = videoOutput
        onDispose { if (PictureInPicture.output === videoOutput) PictureInPicture.output = null }
    }
    // Whether this player shows the video on screen now: what lets Home go into the small window.
    val playerOpen by vm.playerOpen.collectAsState()
    var pictureShown by remember { mutableStateOf(false) }
    val pipOwner = remember { Any() }
    val showsVideo = pictureShown && (docked || playerOpen)
    DisposableEffect(showsVideo) {
        PictureInPicture.showing(pipOwner, showsVideo)
        onDispose { PictureInPicture.showing(pipOwner, false) }
    }
    val videoSize by vm.player.videoSize.collectAsState()
    // The cover stays in the video's box until a frame of the picture is drawn: waited for afresh each time the video is turned on or another song's come...
    LaunchedEffect(videoOutput, videoMode, shown.videoId) { videoOutput.arm() }
    LaunchedEffect(videoOutput, vm.player) {
        vm.player.firstFrames.drop(1).collect { videoOutput.frameShown() }
    }
    val playback by AppSettings.playback.collectAsState()
    val videoPage = VideoPage(
        // In the small window the picture is drawn there, so none here.
        picture = { crop -> if (!pipActive) VideoSurface(videoOutput, videoSize, Modifier.matchParentSize(), crop) },
        aspect = videoAspect(videoSize),
        playing = com.sonora.data.innertube.VideoQuality.rungOf(videoSize.width, videoSize.height),
        chosen = com.sonora.data.innertube.VideoQuality.chosen(playback, AppSettings.onMeteredNetwork()),
        choices = vm.player::videoChoices,
        choose = vm.player::setVideoQuality,
    )
    PlayerLayout(
        PlayerUiState(
            shown, isPlaying, isSounding, isBuffering, hasNext, shuffle, repeat, duration,
            lyrics, queue, currentIndex, upNext, sound, theme, ui, source, audioFormat,
            shuffleMode, smartShuffleAvailable, coverVideo, canvasVideo, loadingMessage,
            videoMode, videoAvailable,
        ),
        position = rememberPlaybackPosition(vm),
        buffered = vm::bufferedPositionMs,
        actions = actions,
        seeks = rememberSeekCount(vm),
        onCovering = onCovering,
        videoSurface = { if (!pipActive) VideoSurface(videoOutput, videoSize, Modifier.matchParentSize()) },
        videoPage = videoPage,
        docked = docked,
        onVideoShown = { pictureShown = it },
        videoReady = { videoOutput.drawn },
    )
}

/** A count that rises on each manual seek, for the lyrics clock to take a jump cleanly. */
@Composable
fun rememberSeekCount(vm: PlayerViewModel): () -> Long {
    val count = remember { mutableLongStateOf(0L) }
    LaunchedEffect(vm) { vm.seeks.collect { count.longValue++ } }
    return { count.longValue }
}

private enum class Pane { COVER, LYRICS, QUEUE }

/** How the player keeps the "Skip to chorus" button's next chorus up to date. */
internal enum class ChorusWatch {
    /** The button is off, or the song has no chorus found: nothing to look for. */
    OFF,
    /** The controls are out of sight: the button keeps what it had, and nothing is looked at. */
    HOLD,
    /** Paused: looked at again only when the position moves (a seek). */
    ON_MOVE,
    /** Playing, with the button in sight: looked at twice a second. */
    POLL,
}

internal fun chorusWatch(buttonOn: Boolean, hasChoruses: Boolean, controlsHidden: Boolean, playing: Boolean): ChorusWatch = when {
    !buttonOn || !hasChoruses -> ChorusWatch.OFF
    controlsHidden -> ChorusWatch.HOLD
    playing -> ChorusWatch.POLL
    else -> ChorusWatch.ON_MOVE
}

/** Puts one of the system's bars away while [hidden] holds, and brings it back the moment it stops holding. */
@Composable
internal fun SystemBarHider(hidden: Boolean, type: Int) {
    val view = androidx.compose.ui.platform.LocalView.current
    androidx.compose.runtime.DisposableEffect(hidden) {
        var ctx: android.content.Context? = view.context
        while (ctx is android.content.ContextWrapper && ctx !is android.app.Activity) ctx =
            ctx.baseContext
        val window = (ctx as? android.app.Activity)?.window
        if (window == null || !hidden) return@DisposableEffect onDispose {}
        val bars = androidx.core.view.WindowCompat.getInsetsController(window, view)
        bars.systemBarsBehavior =
            androidx.core.view.WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars.hide(type)
        onDispose { bars.show(type) }
    }
}

@Composable
@OptIn(ExperimentalLayoutApi::class)
fun PlayerLayout(
    state: PlayerUiState,
    position: () -> Long,
    buffered: () -> Long,
    actions: PlayerActions,
    /** Rises on each manual seek, for the lyrics clock to take jumps cleanly. */
    seeks: () -> Long = { 0L },
    initialLyrics: Boolean = false,
    onCovering: (Boolean) -> Unit = {},
    /** Docked in a pane beside the page, on a large screen: the upright layout whatever the screen's orientation, nothing to drag down, and [PlayerActions... */
    docked: Boolean = false,
    /** The playback player's video picture, for the cover to show in video mode. */
    videoSurface: @Composable androidx.compose.foundation.layout.BoxScope.() -> Unit = {},
    /** The full-screen video page's hooks into the player; null offers no full screen. */
    videoPage: VideoPage? = null,
    /** Hears whether the music video is on screen here (the cover's place, sideways or full screen). */
    onVideoShown: (Boolean) -> Unit = {},
    /** A frame of the picture has been drawn since the video was turned on; until then its box shows the cover. */
    videoReady: () -> Boolean = { true },
) {
    val current = state.song
    val theme = state.theme
    val sound = state.sound
    val isEpisode = remember(current.videoId) {
        com.sonora.data.podcasts.Podcasts.isEpisode(current.videoId) || com.sonora.data.podcasts.PodcastFeeds.isFeedEpisode(current.videoId) ||
                com.sonora.data.audiobooks.Audiobooks.isChapter(current.videoId)
    }

    var paneName by rememberSaveable { mutableStateOf(if (initialLyrics) Pane.LYRICS.name else Pane.COVER.name) }
    val pane = Pane.valueOf(paneName)
    // The cover between the lyrics or queue header and the full cover: tap the
    // small one and it grows into the big one (the lyrics make way); swipe up on
    // the big one and it goes back into the header of the view it came from.
    var returnPane by rememberSaveable { mutableStateOf<String?>(null) }
    // The list last shown, so it stays put while the page goes back to the cover.
    var lastList by rememberSaveable { mutableStateOf(Pane.LYRICS.name) }
    LaunchedEffect(pane) { if (pane != Pane.COVER) lastList = pane.name }
    var smallCover by remember { mutableStateOf<androidx.compose.ui.geometry.Rect?>(null) }
    // Where the title row sits under the full cover, kept from when it was last at rest,
    // so it can travel with the cover into the header and back.
    var bigTitle by remember { mutableStateOf<androidx.compose.ui.geometry.Rect?>(null) }
    var toggleHome by remember { mutableStateOf<androidx.compose.ui.geometry.Rect?>(null) }
    val flight = remember { PaneFlight() }
    // The one clock of the cover <-> lists change, 0 on the cover and 1 on the lists: the
    // finger or the flight while the cover moves, else a short ease. The page, the status
    // line, the grab pill and the button pill all read it, so they move as one.
    val listsShown =
        remember { androidx.compose.animation.core.Animatable(if (pane == Pane.COVER) 0f else 1f) }

    fun paneProgress(): Float = if (flight.active) {
        if (flight.toSmall) flight.progress else 1f - flight.progress
    } else listsShown.value

    var showRemix by remember { mutableStateOf(false) }
    var showSpeed by remember { mutableStateOf(false) }
    var showCast by remember { mutableStateOf(false) }
    var showOutput by remember { mutableStateOf(false) }
    // The "…" menu: written by the buttons, read only by SheetSlot and the controls' countdown.
    val menuOpen = remember { mutableStateOf(false) }
    var showMenu by menuOpen
    var showSleep by remember { mutableStateOf(false) }
    var showComments by remember { mutableStateOf(false) }
    var showOffset by remember { mutableStateOf(false) }
    var showLyricsSource by remember { mutableStateOf(false) }
    // The song sheet over the player: closed, open on the song, or open with About song on top.
    var songSheet by remember { mutableStateOf(SongSheetOpen.CLOSED) }
    var showCredits by remember { mutableStateOf(false) }
    var showSignal by remember { mutableStateOf(false) }
    val context = LocalContext.current
    val clipboard = remember { context.getSystemService(ClipboardManager::class.java) }
    // Lyrics run on their own clock, shifted by this song's offset, or the
    // one found by comparing lyrics sources when none is set.
    val lyricsSettings by AppSettings.lyrics.collectAsState()
    val autoOffsetMs =
        ((state.lyrics as? LyricsState.Found)?.lyrics as? com.sonora.data.lyrics.Lyrics.Synced)?.autoOffsetMs
            ?: 0L
    val offsetMs = com.sonora.data.lyrics.lyricsOffset(
        lyricsSettings.offsets[current.videoId],
        (state.lyrics as? LyricsState.Found)?.lyrics
    )
    val lyricsPosition: () -> Long = { position() + offsetMs }
    // For the lyrics clock: the intent to play (true through a buffer stall, so the
    // words coast rather than snapping back), and [seeks], which rises on each seek so
    // a jump is taken cleanly instead of being refused as a backward reading.
    val lyricsPlaying: () -> Boolean = { state.isPlaying || state.isBuffering }
    val lyricsSeeks: () -> Long = seeks
    // Long-press on the line being sung: shift this song's lyrics so that line starts now.
    val syncLine: (Long) -> Unit = { lineStart ->
        val shift = lineStart - position()
        AppSettings.setLyricsOffset(current.videoId, shift)
        com.sonora.data.Pills.info(
            com.sonora.i18n.Tr.t("Lyrics moved %+.1f s for this song").format(shift / 1000f),
            context
        )
    }
    // Lyrics take the screen: the controls go after LYRICS_FOCUS_MS untouched while
    // synced lyrics play on the lyrics view, and come back at the next touch.
    var touchedAt by remember { mutableLongStateOf(System.currentTimeMillis()) }
    var controlsAway by remember { mutableStateOf(false) }
    var seenTouch by remember { mutableLongStateOf(touchedAt) }
    val artworkMotion = com.sonora.ui.components.rememberArtworkMotion(state.isPlaying && state.ui.movingCover && !state.ui.reduceAnimation)
    val lyricsFocusable = state.ui.lyricsFocus && pane == Pane.LYRICS && state.isPlaying &&
            ((state.lyrics as? LyricsState.Found)?.lyrics is com.sonora.data.lyrics.Lyrics.Synced)
    // A Canvas playing on the cover takes the screen the same way: the controls slide down and leave the title over the video.
    var canvasDrawn by remember(state.canvasVideo) { mutableStateOf(false) }
    val canvasFocusable = state.ui.canvasFocus && pane == Pane.COVER && state.canvasVideo != null && canvasDrawn && state.isSounding && !state.videoMode &&
            !docked && !state.ui.reduceAnimation && state.ui.playerStyle != PlayerStyle.LYRICS_FIRST
    // A video playing on the cover takes the screen the same way, under its own setting,
    // apart from the Canvas': the controls slide down and leave the title over the picture.
    val videoFocusable = state.ui.videoFocus && pane == Pane.COVER && state.videoMode && state.isPlaying && videoReady() &&
            !docked && !state.ui.reduceAnimation && state.ui.playerStyle != PlayerStyle.LYRICS_FIRST
    val focusable = lyricsFocusable || canvasFocusable || videoFocusable
    // Read only inside the countdown below, never while composing: a sheet opening or
    // closing (the "…" menu) and every touch (the tap that opens it) composed this whole
    // player again, in the very frame the sheet began to move; see SheetSlot.
    val sheetOpen: () -> Boolean = {
        showMenu || showRemix || showSpeed || showSleep || showCast || showOffset || showLyricsSource || songSheet != SongSheetOpen.CLOSED || showCredits || showSignal
    }
    // The view the countdown was started on: moving from the Canvas to the lyrics brings the
    // controls back, and they go again from there after their own few seconds.
    val focusPane = remember { arrayOf(pane) }
    LaunchedEffect(focusable, pane) {
        androidx.compose.runtime.snapshotFlow { touchedAt to sheetOpen() }.collectLatest { (touched, open) ->
            // A sheet opening or closing leaves the controls as they are, the tap that opened
            // it included: bringing them back resized the lyrics under the sheet as it slid
            // up, and the sheet stuttered. The countdown starts again once it's gone.
            if (open) { seenTouch = touched; return@collectLatest }
            if (!focusable || touched != seenTouch || pane != focusPane[0]) controlsAway = false
            seenTouch = touched
            focusPane[0] = pane
            if (!focusable) return@collectLatest
            delay(LYRICS_FOCUS_MS)
            controlsAway = true
        }
    }
    // Swiping up through the lyrics slides the controls down out of the way; scrolling back down through them brings them up again, and so does a tap any...
    var scrolledAway by remember { mutableStateOf(false) }
    LaunchedEffect(pane) { if (pane != Pane.LYRICS) scrolledAway = false }
    val swipePx = with(LocalDensity.current) { 24.dp.toPx() }
    val lyricsScroll = remember(swipePx) {
        object : androidx.compose.ui.input.nestedscroll.NestedScrollConnection {
            private var run = 0f
            override fun onPreScroll(
                available: androidx.compose.ui.geometry.Offset,
                source: androidx.compose.ui.input.nestedscroll.NestedScrollSource
            ): androidx.compose.ui.geometry.Offset {
                if (source != androidx.compose.ui.input.nestedscroll.NestedScrollSource.UserInput) return androidx.compose.ui.geometry.Offset.Zero
                val dy = available.y
                if ((run > 0f && dy < 0f) || (run < 0f && dy > 0f)) run = 0f
                run += dy
                if (run <= -swipePx) {
                    scrolledAway = true; run = 0f
                } else if (run >= swipePx) {
                    scrolledAway = false; run = 0f
                }
                return androidx.compose.ui.geometry.Offset.Zero
            }
        }
    }
    val controlsHidden = controlsAway || (scrolledAway && pane == Pane.LYRICS)
    val liked by LibraryStore.liked.collectAsState()
    val isLiked = liked.any { it.videoId == current.videoId }
    val device = rememberOutputDeviceName()
    val outputRoute = rememberOutputRoute()
    val sleepLabel = sleepTimerLabel()

    // Drag down anywhere outside the lyrics and queue lists to close.
    var dragOffset by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    var settling by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }
    val swipe = remember { PlayerSwipe() }
    // Where the swipe started, and the player's parts by name, for its log line.
    val swipeFrom = remember { arrayOf(androidx.compose.ui.geometry.Offset.Zero) }
    val swipeRegions = remember { SwipeRegions() }
    // The lyrics' word on a swipe down over them: the lists' lyrics (and the lyrics on the
    // player's side), and the lyrics-first layout's own, both kept built at once.
    val listLyrics = remember { LyricsReach() }
    val pageLyrics = remember { LyricsReach() }
    val densityValue = LocalDensity.current.density
    val covering by rememberUpdatedState(onCovering)
    LaunchedEffect(Unit) {
        snapshotFlow { dragOffset == 0f }.distinctUntilChanged().collect { covering(it) }
    }
    // With their settings on, the system's bars are put away on the lyrics: the navigation bar along the bottom and the status bar along the top.
    val atRest = !docked && dragOffset == 0f
    SystemBarHider(
        atRest && pane == Pane.LYRICS && state.ui.hideNavigationBarOnLyrics,
        androidx.core.view.WindowInsetsCompat.Type.navigationBars()
    )
    SystemBarHider(
        atRest && pane == Pane.LYRICS && state.ui.hideStatusBarOnLyrics,
        androidx.core.view.WindowInsetsCompat.Type.statusBars()
    )
    // The cover leaves the card as it's dragged down and shrinks toward the
    // mini player with the finger; let go short and it settles back with the card.
    LaunchedEffect(docked, state.ui.reduceAnimation) {
        if (docked || state.ui.reduceAnimation) return@LaunchedEffect
        // When the whole player shrinks into the mini player, the cover goes with it instead.
        snapshotFlow { dragOffset }.collect {
            if (!com.sonora.ui.components.PlayerMorph.sheetMorph) com.sonora.ui.components.PlayerMorph.dragClose(
                it
            )
        }
    }
    val scope = rememberCoroutineScope()
    val dismissPx = with(LocalDensity.current) { 140.dp.toPx() }
    val cardCornerPx = with(LocalDensity.current) { 40.dp.toPx() }
    val backdrop = rememberLayerBackdrop()
    val style = state.ui.playerStyle
    val apple = style == PlayerStyle.APPLE_MUSIC
    val matte = com.sonora.ui.theme.matteMetallicLook()
    val amoled = theme.playerBackground == com.sonora.data.settings.PlayerBackground.AMOLED
    // A Spotify Canvas is drawn behind the player, in the cover's place, by every background but
    // AMOLED black, which keeps the screen black and so never draws it. Only where it's drawn does
    // the cover step aside for it: under AMOLED the cover stays, the Canvas or not.
    val canvasBehind = state.canvasVideo != null && !state.videoMode && !amoled
    val minimal = style == PlayerStyle.MINIMAL
    // Docked in a short window (an unfolded phone on its side), the extras
    // under the controls make way so the cover keeps some size.
    val windowHeight =
        with(LocalDensity.current) { androidx.compose.ui.platform.LocalWindowInfo.current.containerSize.height.toDp() }
    val roomy = !docked || windowHeight >= DOCKED_ROOMY_HEIGHT
    // On its side the player has its own layout.
    val landscape =
        !docked && LocalConfiguration.current.orientation == Configuration.ORIENTATION_LANDSCAPE
    // Upright on a large screen (a tablet, an unfolded foldable) the player's column keeps
    // to a phone-like width in the middle, its backdrop still the whole screen: stretched
    // across it, the skip buttons sat a hand's width from Play and the cover filled the top.
    val uprightSide = LocalConfiguration.current.let { config ->
        if (docked || minOf(config.screenWidthDp, config.screenHeightDp) < com.sonora.ui.LARGE_SCREEN_MIN_DP) 24.dp
        else maxOf(24.dp, (config.screenWidthDp.dp - UPRIGHT_MAX_WIDTH) / 2)
    }
    // Full-screen cover only fits the layouts built around a plain square cover.
    // The Full-screen cover art switch decides, in the Apple-inspired style too (choosing that style turns it on).
    // The Poster layout always gives the player its cover edge to edge, as its pages have.
    val posterPlayer = state.ui.pageLayout == com.sonora.data.settings.PageLayout.POSTER
    val fullCover =
        !landscape && !amoled && (state.ui.fullScreenCover || posterPlayer) && pane == Pane.COVER && (apple || style == PlayerStyle.CLASSIC || style == PlayerStyle.MINIMAL)
    // Where the cover area ends, measured from the top of the player, so a
    // full-screen cover can run down to the title on any screen height.
    var playerCoords by remember {
        mutableStateOf<androidx.compose.ui.layout.LayoutCoordinates?>(
            null
        )
    }
    var coverBottomPx by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }

    // The plain cover flies, square or edge to edge; the vinyl, cassette and other designs just change view.
    // (The same test as Settings' and the flying cover's, playerCoverEdgeToEdge.)
    val fullStyle = !landscape && com.sonora.ui.components.playerCoverEdgeToEdge(state.ui, theme)
    // While the music video shows, it takes the cover's region in every style: a box with a
    // card's corners filling the region edge to edge, or as wide as the square cover (see
    // VideoCoverPane). Sideways keeps the designs' own frames: the takeover is a portrait layout.
    val videoTakeover = state.videoMode && !landscape
    // The one clock of the change between the song and its video: 0 shows the layout's own cover, 1 the video's box.
    val videoMorph = remember { androidx.compose.animation.core.Animatable(if (videoTakeover) 1f else 0f) }
    LaunchedEffect(state.videoMode, landscape, state.ui.reduceAnimation) {
        val target = if (state.videoMode) 1f else 0f
        if (landscape || state.ui.reduceAnimation) videoMorph.snapTo(target)
        else videoMorph.animateTo(target, tween(VIDEO_BOX_MS, easing = VIDEO_BOX_EASING))
    }
    val videoMoving by remember { androidx.compose.runtime.derivedStateOf { videoMorph.value > 0f } }
    val videoSettled by remember { androidx.compose.runtime.derivedStateOf { videoMorph.value >= 1f } }
    val videoBox = !landscape && (videoTakeover || videoMoving)
    // The layout's own cover is kept built under the box while it morphs, so it's there,
    // loaded, the moment the box hands back to it; gone once the video has settled.
    val styleCoverBuilt = landscape || !videoTakeover || !videoSettled
    // Where the edge-to-edge cover region sits in the player, for the box to grow out of it.
    var edgeCoverAt by remember { mutableStateOf<EdgeCoverAt?>(null) }
    // Where the video's box sits at rest, for the cover's flight to the lists' header to leave from.
    // A plain holder, not state: it changes on every frame of the box's easing, and nothing
    // has to be composed again for that; the flight reads it as it sets off.
    val videoBoxAt = remember { arrayOfNulls<androidx.compose.ui.geometry.Rect>(1) }
    // The music video on the whole screen: opened by its button, or by turning the phone on
    // its side while the video shows. Opened by turning, it closes when the phone is turned
    // upright again; closed sideways, the landscape player shows the video until the next turn.
    val fullScreenOffered = videoPage != null && !docked && state.videoMode
    var videoFullName by rememberSaveable { mutableStateOf<String?>(null) }
    val videoFull = videoFullName?.let(FullScreenEntry::valueOf)?.takeIf { fullScreenOffered }
    LaunchedEffect(fullScreenOffered) { if (!fullScreenOffered) videoFullName = null }
    LaunchedEffect(landscape) {
        if (landscape && fullScreenOffered && videoFullName == null) videoFullName = FullScreenEntry.ROTATION.name
        if (!landscape && videoFullName == FullScreenEntry.ROTATION.name) videoFullName = null
    }
    val openFullScreen: (() -> Unit)? = if (fullScreenOffered) ({ videoFullName = FullScreenEntry.BUTTON.name }) else null
    // The picture shows in one place at a time: while full screen has it, the player's own place stays empty.
    val inlineVideo: @Composable androidx.compose.foundation.layout.BoxScope.() -> Unit = if (videoFull != null) ({}) else videoSurface
    // The same picture for the video's box, which fills it cut to fit where asked.
    val boxPicture: @Composable androidx.compose.foundation.layout.BoxScope.(Boolean) -> Unit = { crop ->
        if (videoFull == null) {
            val picture = videoPage?.picture
            if (picture != null) picture(this, crop) else videoSurface()
        }
    }
    val paneDensity = LocalDensity.current
    // The picture on screen right now: full screen, sideways, or in the cover's place on the
    // cover page (the Lyrics first style's header included), with the player at rest.
    val videoOnScreen = state.videoMode && (docked || dragOffset == 0f) &&
            (videoFull != null || landscape || pane == Pane.COVER)
    val shownNow by rememberUpdatedState(onVideoShown)
    LaunchedEffect(videoOnScreen) { shownNow(videoOnScreen) }
    val flies = !state.ui.reduceAnimation && !docked && !landscape &&
            style != PlayerStyle.VINYL && style != PlayerStyle.CASSETTE && style != PlayerStyle.HALO &&
            style != PlayerStyle.POLAROID && style != PlayerStyle.LYRICS_FIRST
    // The playing cover, fetched at both sizes as soon as it's known: with a Canvas showing
    // nothing else draws it, so the small cover in the lyrics and queue header and the cover
    // flying to it showed an empty frame until it had loaded.
    val prefetchContext = LocalContext.current
    LaunchedEffect(current.thumbnailUrl) {
        val loader = coil3.SingletonImageLoader.get(prefetchContext)
        for (px in listOf(ROW_ART_PX, com.sonora.data.model.PLAYER_ART_PX)) {
            val url = current.thumbnailUrl.artworkAt(px) ?: continue
            loader.enqueue(coil3.request.ImageRequest.Builder(prefetchContext).data(url).build())
        }
    }
    // Where no cover flies (a full-screen cover, the other designs), the cover
    // page itself follows a swipe up: 0 at rest, 1 as far as it goes. Let go
    // past the mark, the lists come in from where it was left, not after.
    var coverLift by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    val liftTravel = with(LocalDensity.current) { COVER_LIFT_TRAVEL.toPx() }
    var liftSettle by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }
    // Gone to the lists: once the cover page has played out, it's at rest for next time.
    LaunchedEffect(pane == Pane.COVER) {
        if (pane != Pane.COVER && coverLift > 0f) {
            delay(COVER_LIFT_RESET_MS)
            liftSettle?.cancel()
            coverLift = 0f
        } else if (pane == Pane.COVER && coverLift > 0f) {
            // Back on the cover by any way at all: it comes back whole, not shrunk where the last swipe left it.
            liftSettle?.cancel()
            coverLift = 0f
        }
    }
    // Where the header's small cover will be, before the lists have ever been shown:
    // the header row starts at the top left of the page, 8dp down, and its cover is 64dp.
    var paneCoords by remember { mutableStateOf<androidx.compose.ui.layout.LayoutCoordinates?>(null) }
    val headerInset = with(LocalDensity.current) { 8.dp.toPx() }
    val headerCover = with(LocalDensity.current) { 64.dp.toPx() }
    fun headerHome(): androidx.compose.ui.geometry.Rect? {
        // The list layer slides in, so its measured header can be temporarily offset.
        // Its resting destination is known from the shared pane before that slide starts.
        val at = paneCoords?.takeIf { it.isAttached }?.positionInRoot() ?: return flight.lastSmall
        return androidx.compose.ui.geometry.Rect(
            at.x,
            at.y + headerInset,
            at.x + headerCover,
            at.y + headerInset + headerCover
        )
    }

    val bleedOverlap = with(LocalDensity.current) { 44.dp.toPx() }

    /** The full cover, in the root. */
    fun bigCover(): androidx.compose.ui.geometry.Rect? {
        // The music video's box, in every style, while it shows.
        if (videoBox) videoBoxAt[0]?.let { return it }
        if (!fullStyle) return (com.sonora.ui.components.PlayerMorph.playerCover
            ?: com.sonora.ui.components.PlayerMorph.lastPlayerCover)?.let(com.sonora.ui.components.PlayerMorph::scaled)
        val c = playerCoords?.takeIf { it.isAttached } ?: return null
        val at = c.positionInRoot()
        val w = c.size.width.toFloat()
        val h = maxOf(w / 0.9f, coverBottomPx + bleedOverlap)
        return androidx.compose.ui.geometry.Rect(
            at.x + (w - h) / 2f,
            at.y,
            at.x + (w + h) / 2f,
            at.y + h
        )
    }

    fun expandCover() {
        liftSettle?.cancel()
        coverLift = 0f
        returnPane = pane.name
        val from = smallCover ?: headerHome()
        if (flies && from != null) flight.start(from, toSmall = false)
        paneName = Pane.COVER.name
    }

    // Before the lists have ever been shown, where the header's cover will be is worked out.
    fun knowHeader() {
        if (flight.lastSmall == null) flight.lastSmall = headerHome()
    }

    fun collapseCover(fly: Boolean = true) {
        val back = returnPane?.let { runCatching { Pane.valueOf(it) }.getOrNull() }
            ?.takeIf { it != Pane.COVER } ?: Pane.QUEUE
        val from = bigCover()
        smallCover = null
        knowHeader()
        // A swipe already carrying the cover: it goes on from where the finger let go.
        if (flight.following) flight.finish()
        else if (fly && flies && from != null) flight.start(
            from,
            toSmall = true,
            destination = headerHome()
        )
        paneName = back.name
        returnPane = null
    }

    // The Lyrics and Queue buttons: from the full cover the cover flies into the list's
    // header, as a swipe up takes it, and back out of it to the full cover.
    fun toggle(p: Pane) {
        val next = if (pane == p) Pane.COVER else p
        when {
            style == PlayerStyle.LYRICS_FIRST -> paneName = next.name
            pane == Pane.COVER && next != Pane.COVER -> {
                returnPane = next.name; collapseCover()
            }

            pane != Pane.COVER && next == Pane.COVER -> expandCover()
            else -> paneName = next.name
        }
    }
    // The phone's back button steps out of a list pane to the cover first, the same
    // way the pane's own button does; only a press on the cover leaves the player.
    androidx.activity.compose.BackHandler(enabled = atRest && pane != Pane.COVER) {
        toggle(pane)
    }
    // Flies the cover to wherever its new place turns out to be, once that's laid out.
    LaunchedEffect(flight.runs) {
        if (flight.runs == 0) return@LaunchedEffect
        val run = flight.runs
        try {
            flight.t.snapTo(flight.startAt)
            flight.primed = true
            flight.following = false
            var frames = 0
            while (flight.target(
                    smallCover,
                    bigCover()
                ) == null && frames++ < 30
            ) androidx.compose.runtime.withFrameNanos { }
            if (flight.target(smallCover, bigCover()) == null) return@LaunchedEffect
            // Let the destination list compose and lay out before starting the clock.
            // Otherwise that expensive first frame can consume the entire flight.
            repeat(2) { androidx.compose.runtime.withFrameNanos { } }
            val left = 1f - flight.t.value
            flight.t.animateTo(
                1f,
                tween(
                    (440 * left).toInt().coerceAtLeast(160),
                    easing = androidx.compose.animation.core.CubicBezierEasing(0.2f, 0f, 0f, 1f)
                )
            )
        } finally {
            flight.endRun(run)
        }
    }
    var upPull by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    // A swipe up opens the lyrics or queue only from the cover and its title, not from the
    // seek bar, buttons and volume under them.
    var upAllowed by remember { mutableStateOf(true) }
    var revealing by remember { mutableStateOf(false) }
    var revealRun by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    val upPx = with(LocalDensity.current) { 64.dp.toPx() }
    var coverSettle by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }
    // The full cover follows a swipe up toward the header it goes back into,
    // when it's known where that header's cover sits.
    val followsSwipe = flies && pane == Pane.COVER && style != PlayerStyle.LYRICS_FIRST
    // Only enough to know which way is up: at 120dp, on a dense screen the full cover sat
    // just under it from the header, so the cover never followed the finger and the page
    // was lifted and faded instead, then held there until the queue cut in.
    val minFlightTravel = with(LocalDensity.current) { 32.dp.toPx() }
    fun followUp() {
        // Not over a tap's flight already on its way.
        if (!followsSwipe || (flight.active && !flight.following)) return
        val big = bigCover()
        if (flight.following) {
            flight.pull = (-upPull / flight.travel).coerceIn(0f, 1f)
            return
        }
        val home = headerHome() ?: return
        // Measured centre to centre: the full cover's top can sit level with the
        // header's, so a top-to-top distance came out at nothing and the cover
        // never followed the finger.
        val travel = (big?.center?.y ?: 0f) - home.center.y
        if (upPull < 0f && big != null && big.height > home.height * 2f && travel > minFlightTravel) {
            // Only from the full cover as it is now: a position left from an earlier
            // flight (no bigger than the small one) made the cover leap to the
            // header at the first touch and freeze there.
            flight.follow(big, home, (-upPull / travel).coerceIn(0f, 1f), travel)
        }
    }

    val headerIn = remember {
        androidx.compose.animation.core.Animatable(if (com.sonora.ui.components.PlayerMorph.expanding && !state.ui.reduceAnimation) 0f else 1f)
    }
    // Run in the page's own scope: the open's flag clears when the cover lands, a little
    // before this has finished, and that mustn't cut it short.
    val headerScope = rememberCoroutineScope()
    LaunchedEffect(com.sonora.ui.components.PlayerMorph.expanding) {
        if (!com.sonora.ui.components.PlayerMorph.expanding) return@LaunchedEffect
        headerScope.launch {
            if (state.ui.reduceAnimation) {
                headerIn.snapTo(1f); return@launch
            }
            headerIn.snapTo(0f)
            headerIn.animateTo(
                1f, androidx.compose.animation.core.tween(
                    com.sonora.ui.components.SHEET_OPEN_MS,
                    delayMillis = com.sonora.ui.components.SHEET_OPEN_MS / 4,
                    easing = com.sonora.ui.components.SHEET_EASING
                )
            )
        }
    }

    val listsGone by remember { androidx.compose.runtime.derivedStateOf { paneProgress() <= 0.001f } }
    val listsFull by remember { androidx.compose.runtime.derivedStateOf { paneProgress() >= 0.999f } }

    // A tap on the song's title or artists, anywhere in the player, opens the song sheet.
    val openSongSheet = remember { { songSheet = SongSheetOpen.SONG } }
    CompositionLocalProvider(LocalSongSheet provides openSongSheet) {
        PlayerTheme(seed = rememberArtworkSeed(current.thumbnailUrl, keepLast = true), settings = theme, neutral = apple) {
            // "Playing from", whose room it is, or the remix pill.
            val statusLine: @Composable () -> Unit = {
                val room by Together.room.collectAsState()
                AnimatedContent(
                    sound.isDefault to isEpisode,
                    label = "remixPill"
                ) { (normal, episode) ->
                    if (room != null) {
                        TogetherPill(room!!, actions.openTogether)
                    } else if (episode) {
                        AssistChip(
                            onClick = { showSpeed = true },
                            label = {
                                Text(
                                    if (sound.speed == 1f) "Speed: 1×" else "Speed: %.2f×".format(
                                        sound.speed
                                    )
                                )
                            },
                            leadingIcon = {
                                Icon(
                                    ImageVector.vectorResource(AppIcons.Speed),
                                    null,
                                    Modifier.size(18.dp)
                                )
                            },
                            colors = AssistChipDefaults.assistChipColors(
                                containerColor = if (sound.speed != 1f) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainerHigh,
                                labelColor = if (sound.speed != 1f) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurface,
                                leadingIconContentColor = if (sound.speed != 1f) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurface,
                            ),
                        )
                    } else if (normal) {
                        if (!state.ui.hideSongStatus) SongStatus(state.source)
                    } else {
                        AssistChip(
                            onClick = { showRemix = true },
                            label = { Text(RemixPreset.matching(sound)?.label ?: "Custom remix") },
                            leadingIcon = {
                                Icon(
                                    ImageVector.vectorResource(AppIcons.GraphicEq),
                                    null,
                                    Modifier.size(18.dp)
                                )
                            },
                            colors = AssistChipDefaults.assistChipColors(
                                containerColor = MaterialTheme.colorScheme.primaryContainer,
                                labelColor = MaterialTheme.colorScheme.onPrimaryContainer,
                                leadingIconContentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                            ),
                        )
                    }
                }
            }

            // Settings › Keep the screen on for lyrics: only while the lyrics are the page in view and a song plays; paused, the screen may sleep as usual.
            val lyricsInView = pane == Pane.LYRICS || (pane == Pane.COVER && style == PlayerStyle.LYRICS_FIRST && !landscape)
            // The lyrics hold goes through ScreenHolds under its own name, like the video's do: the keepScreenOn modifier wrote the window's flag itself and the...
            val lyricsView = androidx.compose.ui.platform.LocalView.current
            androidx.compose.runtime.SideEffect {
                ScreenHolds.set(lyricsView, "lyrics", state.ui.keepScreenOnLyrics && lyricsInView && (state.isPlaying || state.isBuffering))
            }
            DisposableEffect(Unit) {
                onDispose { ScreenHolds.set(lyricsView, "lyrics", false) }
            }
            // The swipe on the player (see PlayerSwipe): its steps, its start and its end, set afresh
            // on each composition, as the drag's own callbacks were.
            // The part of the player at a point in it, by name, for the log line.
            val swipeRegionAt: (androidx.compose.ui.geometry.Offset) -> String = { at ->
                playerCoords?.takeIf { it.isAttached }?.localToRoot(at)?.let(swipeRegions::at) ?: "background"
            }
            val swipeBy: (Float) -> Unit = { delta ->
                var d = delta
                // Back down after a swipe up: the cover comes back with the finger first.
                if (upPull < 0f && d > 0f) {
                    val back = minOf(d, -upPull)
                    upPull += back
                    d -= back
                }
                // Controls away over a Canvas: a short swipe up only brings them back.
                if (revealing && d < 0f && dragOffset == 0f) {
                    revealRun += d
                    if (revealRun <= -swipePx) { touchedAt = System.currentTimeMillis(); revealing = false }
                }
                // Upward, with the card at rest: a swipe up on the cover, counted on its own.
                if (d < 0f && dragOffset == 0f) {
                    if (upAllowed) upPull += d; d = 0f
                }
                dragOffset = (dragOffset + d).coerceAtLeast(0f)
                // The card shrinks toward the mini player under the finger.
                if (com.sonora.ui.components.PlayerMorph.sheetMorph) com.sonora.ui.components.PlayerMorph.sheetDrag =
                    dragOffset
                // The swipe has turned into a close: end the follow now, not at release, so the close runs on the plain state and the flight stops holding the cover...
                if (dragOffset > 0f && flight.following) flight.end()
                followUp()
                // When the cover itself can't fly with the finger, the whole cover page
                // lifts with it instead, so a swipe up always moves something.
                if (pane == Pane.COVER && style != PlayerStyle.LYRICS_FIRST && !flight.following) {
                    coverLift = (-upPull / liftTravel).coerceIn(0f, 1f)
                }
            }
            val swipeStart: (androidx.compose.ui.geometry.Offset) -> Unit = { at ->
                swipeFrom[0] = at
                // Started below the title (on the controls): no swipe up there. Wherever the
                // title is, measured on the cover; in other layouts it isn't, and any place does.
                val title = bigTitle
                val top = playerCoords?.takeIf { it.isAttached }?.positionInRoot()?.y
                upAllowed = pane != Pane.COVER || title == null || top == null || at.y <= title.bottom - top
                // With the controls away over a Canvas the swipe brings them back, and the
                // rest of it doesn't go on to the lyrics or queue.
                revealing = controlsAway && pane == Pane.COVER
                revealRun = 0f
                if (revealing) upAllowed = false
                settling?.cancel()
                coverSettle?.cancel()
                liftSettle?.cancel()
                upPull = when {
                    flight.following -> -flight.pull * flight.travel
                    pane == Pane.COVER && coverLift > 0f -> -coverLift * liftTravel
                    else -> 0f
                }
            }
            val swipeStop: (SwipeEnd) -> Unit = { end ->
                val velocity = end.velocity
                val speed = maxOf(end.velocity, end.finger)
                val rule = closeRule(dragOffset, speed, dismissPx, densityValue)
                // For "Copy log": every swipe down's end, and what came of it.
                fun logSwipe(result: String) {
                    if (dragOffset <= 0f && rule == CloseRule.NONE) return
                    com.sonora.data.DebugLog.d(
                        SWIPE_LOG_TAG,
                        swipeLogLine(swipeRegionAt(swipeFrom[0]), pane.name.lowercase(), end.early, dragOffset, end.ms, end, rule, result, densityValue),
                    )
                }
                // Up a little, then down in the same swipe: the up part came undone on the way
                // down, so its cover is put back at once, and the card settles or closes below
                // as any pull down does. Settling only the cover had left the card shrunk, stuck.
                if (dragOffset > 0f && (flight.following || coverLift > 0f)) {
                    if (flight.following) flight.end()
                    liftSettle?.cancel()
                    coverLift = 0f
                    upPull = 0f
                }
                if (pane == Pane.COVER && style != PlayerStyle.LYRICS_FIRST && dragOffset == 0f && (upPull < -upPx || velocity < -1_500f || flight.pull > 0.3f)) {
                    // Swiped up on the cover: it goes back up into the lyrics or queue header.
                    // A lifted cover page keeps rising at the finger's speed as it leaves,
                    // so nothing stops or jumps back at the moment of letting go.
                    val lifted = coverLift > 0f
                    collapseCover(fly = !lifted)
                    if (lifted) liftSettle = scope.launch {
                        androidx.compose.animation.core.animate(
                            coverLift,
                            1f,
                            -velocity / liftTravel,
                            spring(dampingRatio = 1f, stiffness = 420f)
                        ) { v, _ ->
                            coverLift = v.coerceIn(0f, 1f)
                        }
                    }
                    upPull = 0f
                } else if (coverLift > 0f && dragOffset == 0f) {
                    // Short of it: the cover page settles back down.
                    liftSettle = scope.launch {
                        androidx.compose.animation.core.animate(
                            coverLift,
                            0f,
                            -velocity / liftTravel,
                            spring(dampingRatio = 0.85f, stiffness = 500f)
                        ) { v, _ ->
                            coverLift = v.coerceIn(0f, 1f)
                        }
                    }
                    upPull = 0f
                } else if (flight.following && dragOffset == 0f) {
                    // Short of it: the cover settles back into its place.
                    coverSettle = scope.launch {
                        androidx.compose.animation.core.animate(
                            flight.pull,
                            0f,
                            -velocity / flight.travel,
                            spring(dampingRatio = 0.85f, stiffness = 500f)
                        ) { v, _ ->
                            flight.pull = v.coerceIn(0f, 1f)
                        }
                        flight.end()
                    }
                    upPull = 0f
                } else if (rule != CloseRule.NONE) {
                    logSwipe("closed")
                    // Closing from a list: the player goes back to its cover first, so the shrink starts from the cover page and the player reopens whole - not with the...
                    if (pane != Pane.COVER) {
                        liftSettle?.cancel()
                        coverSettle?.cancel()
                        coverLift = 0f
                        upPull = 0f
                        paneName = Pane.COVER.name
                        returnPane = null
                    }
                    val size = playerCoords?.takeIf { it.isAttached }?.size
                    if (com.sonora.ui.components.PlayerMorph.sheetMorph && size != null) {
                        // The card is already part of the way to the mini player, under
                        // the finger; the shrink carries on from there at the finger's speed.
                        val travel = (com.sonora.ui.components.PlayerMorph.miniBar?.top
                            ?: size.height * 0.85f).coerceAtLeast(1f)
                        com.sonora.ui.components.PlayerMorph.sheetFling =
                            -speed.coerceAtLeast(0f) / travel
                        dragOffset = 0f
                    }
                    // Otherwise leave the card as it is: the exit slide carries it away from here.
                    actions.collapse()
                } else {
                    logSwipe("stayed")
                    settling = scope.launch {
                        androidx.compose.animation.core.animate(
                            dragOffset,
                            0f,
                            velocity,
                            spring(dampingRatio = 0.82f, stiffness = 420f)
                        ) { v, _ ->
                            dragOffset = v.coerceAtLeast(0f)
                            if (com.sonora.ui.components.PlayerMorph.sheetMorph) com.sonora.ui.components.PlayerMorph.sheetDrag =
                                dragOffset
                        }
                        dragOffset = 0f
                        com.sonora.ui.components.PlayerMorph.sheetDrag = 0f
                    }
                }
            }
            androidx.compose.runtime.SideEffect {
                swipe.onDelta = swipeBy
                swipe.onStart = swipeStart
                swipe.onStop = swipeStop
                // The lyrics in view, if they are: the lists' (or the side's, on its side), or the
                // lyrics-first layout's page.
                val lyricsUp = when {
                    pane == Pane.LYRICS -> listLyrics
                    pane == Pane.COVER && style == PlayerStyle.LYRICS_FIRST && !landscape -> pageLyrics
                    else -> null
                }
                // Taken first wherever no list is under the finger: anywhere on the cover page (but the lyrics-first layout's, which is a list), and around the lists...
                swipe.earlyAt = { at ->
                    val listsUp = pane != Pane.COVER || style == PlayerStyle.LYRICS_FIRST
                    val root = playerCoords?.takeIf { it.isAttached }?.localToRoot(at)
                    when {
                        !listsUp -> true
                        root == null -> false
                        landscape -> lyricsUp != null && lyricsUp.bounds?.contains(root) == true && lyricsUp.swipeDownIsPlayers()
                        else -> {
                            val lists = paneCoords?.takeIf { it.isAttached }?.boundsInRoot()
                            lists != null && (!lists.contains(root) || lyricsUp?.swipeDownIsPlayers() == true)
                        }
                    }
                }
                // A drag down the lyrics took to scroll back goes on as the player's once they're at their top.
                swipe.handOverAt = { at ->
                    val root = playerCoords?.takeIf { it.isAttached }?.localToRoot(at)
                    root != null && lyricsUp != null && lyricsUp.bounds?.contains(root) == true && lyricsUp.atTop()
                }
                swipe.onTaken = { at, moved ->
                    com.sonora.data.DebugLog.d(SWIPE_LOG_TAG, takenLogLine(swipeRegionAt(at), pane.name.lowercase(), moved, densityValue))
                }
            }
            Box(
                Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        // Dragging down turns the player into a card over the app, the way iOS sheets do: it shrinks from the top edge and its corners round, so the screen b...
                        if (com.sonora.ui.components.PlayerMorph.sheetMorph) return@graphicsLayer
                        val p = (dragOffset / (dismissPx * 2)).coerceIn(0f, 1f)
                        translationY = dragOffset * 0.9f
                        val scale = 1f - 0.12f * p
                        scaleX = scale
                        scaleY = scale
                        transformOrigin = TransformOrigin(0.5f, 0f)
                        shape = RoundedCornerShape(40.dp * p)
                        clip = p > 0f
                    }
                    .playerSwipe(swipe, enabled = !docked)
                    .onGloballyPositioned { playerCoords = it },
            ) {
                // The backdrop is the layer the player's Liquid Glass bends.
                Box(Modifier.fillMaxSize().layerBackdrop(backdrop)) {
                    PlayerBackdrop(
                        theme.playerBackground,
                        current.thumbnailUrl,
                        Modifier.fillMaxSize(),
                        animate = !state.ui.reduceAnimation && !state.ui.stillBackdrops,
                        // While it flies the cover is drawn by the flight, not here as well.
                        // The music video sits in its own box in the cover's place, over the plain backdrop.
                        fullCover = fullStyle,
                        // Not built once the video's box has settled over it; while the box grows out
                        // of it or back into it, it fades on the same clock.
                        fullCoverArt = styleCoverBuilt,
                        fullCoverAlpha = { if (videoBox) 1f - videoMorph.value else 1f },
                        fullCoverVisible = { fullCover && !flight.active },
                        artworkMotion = artworkMotion,
                        fullCoverBottom = with(LocalDensity.current) {
                            coverBottomPx.takeIf { it > 0f }?.toDp()
                        },
                        movingCover = state.ui.movingCover && !state.ui.reduceAnimation,
                        playing = state.isPlaying,
                        canvasPlaying = state.isSounding,
                        change = if (state.ui.reduceAnimation) com.sonora.data.settings.CoverChange.FADE else state.ui.coverChange,
                        index = state.currentIndex,
                        songId = current.videoId,
                        canvas = state.canvasVideo.takeIf { !state.videoMode },
                        video = state.coverVideo,
                        titleTop = with(LocalDensity.current) {
                            bigTitle?.top?.takeIf { it > 0f }?.toDp()
                        },
                        // Lyrics and the queue are read over the whole page, so the Canvas frosts top to bottom.
                        canvasBehindText = pane != Pane.COVER,
                        onCanvasDrawn = { canvasDrawn = it },
                    )
                }


                // Behind the lyrics, the cover's colours drift slowly.
                androidx.compose.animation.AnimatedVisibility(
                    visible = pane == Pane.LYRICS && !landscape && !amoled && !apple && !matte,
                    enter = fadeIn(tween(220)),
                    exit = fadeOut(tween(180)),
                    modifier = Modifier.fillMaxSize(),
                ) {
                    val scheme = MaterialTheme.colorScheme
                    AmbientLights(
                        listOf(
                            scheme.primary,
                            scheme.tertiary,
                            scheme.secondary,
                            scheme.inversePrimary,
                            scheme.primaryContainer
                        ),
                        playing = state.isPlaying,
                        animate = !state.ui.reduceAnimation && !state.ui.stillBackdrops,
                        modifier = Modifier.fillMaxSize(),
                        field = true,
                    )
                }

                // The player draws its own dark surface, so it sets its own text and
                // icon color rather than inheriting the app's (light in light theme).
                CompositionLocalProvider(
                    LocalContentColor provides MaterialTheme.colorScheme.onSurface,
                    LocalBackdrop provides backdrop,
                    LocalHazeState provides null,
                ) {
                    // On its side the cover goes left and the rest stacks on the right;
                    // lyrics and the queue open in the cover's place.
                    if (landscape) {
                        LandscapePlayer(
                            state, position, lyricsPosition, actions,
                            liked = isLiked,
                            device = sleepLabel ?: device.takeIf { !state.ui.hideOutputDevice } ?: "",
                            onLike = { LibraryStore.setLiked(current, !isLiked) },
                            onMore = { showMenu = true },
                            onSignal = { showSignal = true },
                            onLyrics = { toggle(Pane.LYRICS) },
                            onQueue = { toggle(Pane.QUEUE) },
                            showLines = state.ui.lyricsPreview && pane != Pane.LYRICS,
                            videoSurface = inlineVideo,
                            onFullScreen = openFullScreen,
                            onPictureInPicture = actions.pictureInPicture.takeIf { PictureInPicture.buttonShown(state.videoMode, it != null) },
                            videoAspect = videoPage?.aspect ?: 0f,
                            videoReady = videoReady,
                            side = when (pane) {
                                Pane.COVER -> null
                                Pane.LYRICS -> { ->
                                    LyricsView(
                                        state.lyrics,
                                        lyricsPosition,
                                        onSeek = { actions.seekTo((it - offsetMs).coerceAtLeast(0)) },
                                        modifier = Modifier.fillMaxSize().nestedScroll(lyricsScroll)
                                            .swipeRegion(swipeRegions, "lyrics")
                                            .focusIn(!state.ui.reduceAnimation),
                                        reach = listLyrics,
                                        synced = state.ui.syncedLyrics,
                                        blur = state.ui.blurLyrics,
                                        shareSong = current,
                                        shareCanvas = state.canvasVideo,
                                        shareMotion = state.coverVideo,
                                        shareOffsetMs = offsetMs,
                                        onSyncLine = syncLine,
                                        playing = lyricsPlaying,
                                        seeks = lyricsSeeks,
                                    )
                                }

                                Pane.QUEUE -> { ->
                                    QueuePane(
                                        queue = state.queue,
                                        currentIndex = state.currentIndex,
                                        upNext = state.upNext,
                                        isPlaying = state.isPlaying,
                                        shuffle = state.shuffle,
                                        smartShuffle = state.shuffleMode == com.sonora.playback.ShuffleMode.SMART,
                                        shuffled = state.shuffleMode == com.sonora.playback.ShuffleMode.ON && !state.shuffle,
                                        onPlayIndex = actions.playIndex,
                                        onRemoveIndex = actions.removeIndex,
                                        onMove = actions.moveIndex,
                                        onClearUpNext = actions.clearUpNext,
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                }
                            },
                        )
                    } else Column(
                        Modifier.fillMaxSize()
                            .windowInsetsPadding(WindowInsets.systemBarsIgnoringVisibility)
                            .padding(horizontal = uprightSide)
                            // Every touch anywhere on the player, seen before the parts under it
                            // handle it and never taken from them: it counts as being looked at.
                            .pointerInput(Unit) {
                                // Where the touch went down, and whether it has gone further than a tap does.
                                var tapFrom = androidx.compose.ui.geometry.Offset.Zero
                                var tapMoved = false
                                awaitPointerEventScope {
                                    while (true) {
                                        val e =
                                            awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial)
                                        // A tap (on a line, between them, anywhere) brings back the controls
                                        // a swipe up through the lyrics put away.
                                        e.changes.firstOrNull()?.let { c ->
                                            if (c.pressed && !c.previousPressed) {
                                                tapFrom = c.position; tapMoved = false
                                            } else if (c.pressed) {
                                                if ((c.position - tapFrom).getDistance() > viewConfiguration.touchSlop) tapMoved = true
                                            } else if (c.previousPressed && !tapMoved && scrolledAway) {
                                                scrolledAway = false
                                            }
                                        }
                                        val now = System.currentTimeMillis()
                                        // A few times a second is plenty, and keeps a drag from recomposing the player each frame.
                                        // Controls that are away come back when the finger lifts, so a tap that opens a
                                        // sheet (seen in the same event) leaves them where they are.
                                        if (controlsAway) {
                                            if (e.changes.any { it.previousPressed && !it.pressed }) touchedAt =
                                                now
                                        } else if (e.changes.any { it.pressed } && now - touchedAt > 250) touchedAt =
                                            now
                                    }
                                }
                            },
                    ) {
                        // As the player opens, its top comes in after the cover rather than being there from the first frame: the grab handle slides down a little into place...
                        Column(
                            Modifier.fillMaxWidth().padding(top = if (docked) 0.dp else 6.dp),
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            // The grab pill's room; the pill itself is drawn over everything, below.
                            if (!docked) Spacer(Modifier.size(width = 40.dp, height = 5.dp))
                            // Docked, the line stays in the header beside the hide button; otherwise it sits
                            // over the top of the pages and goes as the lyrics or queue come in.
                            if (docked) Box(
                                Modifier.fillMaxWidth().height(48.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Box(
                                    Modifier.align(Alignment.CenterEnd).size(40.dp).clip(CircleShape)
                                        .clickable(onClick = actions.collapse),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        ImageVector.vectorResource(AppIcons.KeyboardArrowRight),
                                        "Hide player",
                                        Modifier.size(26.dp)
                                    )
                                }
                                Box(Modifier.padding(horizontal = 44.dp)) { statusLine() }
                            }
                        }

                        // Cover mode: the art fills the space and the title sits below it.
                        val outerPane = if (pane == Pane.COVER) Pane.COVER else Pane.LYRICS
                        // Like BitChord: the cover page and the lists are both kept built and only their layers move, on one value from 0 (the cover) to 1 (the lists) that t...
                        var listsBuilt by remember { mutableStateOf(outerPane != Pane.COVER) }
                        LaunchedEffect(Unit) { delay(LISTS_PREWARM_MS); listsBuilt = true }
                        // Parked off-screen, the lists are composed but never laid out at their real place or drawn, so a first opening pays for both inside its own flight a...
                        var listsWarmed by remember { mutableStateOf(false) }
                        LaunchedEffect(listsBuilt) {
                            if (listsBuilt && !listsWarmed) {
                                delay(250)
                                repeat(3) { androidx.compose.runtime.withFrameNanos { } }
                                listsWarmed = true
                            }
                        }
                        // The flight's state is followed here, not read while composing: as keys it made this
                        // whole page (the cover page and the lists under it) compose again in the very frame
                        // the cover landed, and that frame's stall was the jolt at the end of every fold.
                        LaunchedEffect(outerPane) {
                            val target = if (outerPane == Pane.COVER) 0f else 1f
                            androidx.compose.runtime.snapshotFlow { flight.following to flight.active }
                                .collectLatest { (following, active) ->
                                    if (following && outerPane == Pane.COVER) {
                                        listsBuilt = true
                                        androidx.compose.runtime.snapshotFlow { flight.pull }
                                            .collect { listsShown.snapTo(it.coerceIn(0f, 1f)) }
                                    } else if (state.ui.reduceAnimation || active) {
                                        listsBuilt = listsBuilt || target == 1f
                                        listsShown.snapTo(target)
                                    } else {
                                        listsBuilt = listsBuilt || target == 1f
                                        val left = kotlin.math.abs(target - listsShown.value)
                                        if (left > 0f) listsShown.animateTo(
                                            target,
                                            tween(
                                                (PANE_SWITCH_MS * left).toInt().coerceAtLeast(120),
                                                easing = FastOutSlowInEasing
                                            )
                                        )
                                    }
                                }
                        }
                        // A flying cover and the page beneath it share a clock, including the
                        // first layout frames. The list must not finish fading in ahead of it.
                        val paneBody: @Composable (Pane, Boolean) -> Unit = { p, hidden ->
                            Column(
                                Modifier.fillMaxSize().graphicsLayer {
                                    // The cover page, carried up by a swipe that's still under the finger.
                                    if (p == Pane.COVER) {
                                        val k = coverLift
                                        translationY = -k * size.height * COVER_LIFT_RISE
                                        val sc = 1f - COVER_LIFT_SHRINK * k
                                        scaleX = sc
                                        scaleY = sc
                                        transformOrigin = TransformOrigin(0.5f, 0f)
                                        alpha = 1f - COVER_LIFT_FADE * k
                                    }
                                },
                            ) {
                                if (p == Pane.COVER && style == PlayerStyle.LYRICS_FIRST) {
                                    // The lyrics are the page; the cover shrinks to the header.
                                    Row(
                                        Modifier.fillMaxWidth().padding(vertical = 8.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        if (videoTakeover) {
                                            // The music video in the header cover's place, as tall, at its own shape.
                                            val shape = (videoPage?.aspect ?: 0f).takeIf { it > 0f } ?: (16f / 9f)
                                            Box(
                                                Modifier.height(84.dp)
                                                    .aspectRatio(shape.coerceIn(0.5f, PictureInPicture.MAX_ASPECT))
                                                    .clip(AppShapes.medium)
                                                    .testTag("video-cover-box"),
                                            ) {
                                                Artwork(current.thumbnailUrl.artworkAt(ROW_ART_PX), Modifier.matchParentSize(), androidx.compose.ui.graphics.RectangleShape)
                                                inlineVideo()
                                            }
                                        } else Artwork(
                                            current.thumbnailUrl.artworkAt(ROW_ART_PX),
                                            Modifier.size(84.dp),
                                            AppShapes.medium
                                        )
                                        Spacer(Modifier.width(16.dp))
                                        TitleRow(
                                            current,
                                            isLiked,
                                            onLike = { LibraryStore.setLiked(current, !isLiked) },
                                            onMore = { showMenu = true },
                                            compact = true
                                        )
                                    }
                                    LyricsView(
                                        state.lyrics,
                                        lyricsPosition,
                                        onSeek = { actions.seekTo((it - offsetMs).coerceAtLeast(0)) },
                                        modifier = Modifier.weight(1f).fillMaxWidth()
                                            .nestedScroll(lyricsScroll),
                                        reach = pageLyrics,
                                        synced = state.ui.syncedLyrics,
                                        blur = state.ui.blurLyrics,
                                        shareSong = current,
                                        shareCanvas = state.canvasVideo,
                                        shareMotion = state.coverVideo,
                                        shareOffsetMs = offsetMs,
                                        onSyncLine = syncLine,
                                        playing = lyricsPlaying,
                                        seeks = lyricsSeeks,
                                        controlsVisible = !controlsHidden,
                                    )
                                } else if (p == Pane.COVER) {
                                    // The cover's gestures, whatever the design: pointed out the first time the
                                    // player opens, and done with once the cover has skipped a song or jumped.
                                    val playerTip = com.sonora.ui.components.rememberTipTarget(
                                        com.sonora.data.tips.Tip.PLAYER,
                                        if (state.ui.doubleTapSeek) "Swipe the cover to skip. Double-tap its left or right side to jump 10 seconds."
                                        else "Swipe the cover sideways to skip a song.",
                                        enabled = !state.videoMode,
                                        inside = true,
                                    )
                                    val coverNext: () -> Unit = { com.sonora.data.tips.Tips.done(com.sonora.data.tips.Tip.PLAYER); actions.next() }
                                    val coverPrevious: () -> Unit = { com.sonora.data.tips.Tips.done(com.sonora.data.tips.Tip.PLAYER); actions.previous() }
                                    val seekBy: (Long) -> Unit = { d ->
                                        com.sonora.data.tips.Tips.done(com.sonora.data.tips.Tip.PLAYER)
                                        actions.seekTo(
                                            // A length not known yet (0) puts no ceiling on the jump, as on the video page.
                                            (position() + d).coerceIn(
                                                0L,
                                                state.durationMs.takeIf { it > 0 } ?: Long.MAX_VALUE
                                            )
                                        )
                                    }
                                    Box(
                                        Modifier.weight(1f).fillMaxWidth()
                                            .then(if (docked) Modifier.fitSquare() else Modifier)
                                            .tipAnchor(playerTip)
                                            // Kept built under the lists, the cover page isn't what's under the finger there.
                                            .swipeRegion(swipeRegions, "cover", on = pane == Pane.COVER),
                                        contentAlignment = Alignment.Center
                                    ) {
                                        // The cover region's place in the edge-to-edge layout: where the backdrop's
                                        // cover ends, and where the video's box grows out of that cover.
                                        val placeEdge: (androidx.compose.ui.layout.LayoutCoordinates) -> Unit = { c ->
                                            // Scaled down under the lists: not its place.
                                            val root = playerCoords
                                            if (!hidden && root != null && root.isAttached && c.isAttached) {
                                                coverBottomPx = root.localPositionOf(c, androidx.compose.ui.geometry.Offset(0f, c.size.height.toFloat())).y
                                                // Only at rest: not carried by a finger or a flight.
                                                if (!flight.active && coverLift == 0f) {
                                                    val at = root.localPositionOf(c, androidx.compose.ui.geometry.Offset.Zero)
                                                    val w = root.size.width.toFloat()
                                                    val height = with(paneDensity) { fullCoverHeight(w.toDp(), coverBottomPx.toDp()) }
                                                    val next = EdgeCoverAt(at, w, with(paneDensity) { height.toPx() }, fullCoverSolid(height))
                                                    if (next != edgeCoverAt) edgeCoverAt = next
                                                }
                                            }
                                        }
                                        // The plain cover has the taps built in; every other design is wrapped in them here.
                                        val ownTaps = !fullCover && style !in listOf(
                                            PlayerStyle.VINYL,
                                            PlayerStyle.CASSETTE,
                                            PlayerStyle.HALO,
                                            PlayerStyle.POLAROID
                                        )
                                        // Upright, the music video always has its own box (below), never a design's frame.
                                        val styleVideo = state.videoMode && !videoBox
                                        val design: @Composable () -> Unit = {
                                            when {
                                                // Keep the full-cover layout mounted while its exit animates.
                                                fullStyle ->
                                                    ArtworkSwipeArea(
                                                        onSwipeNext = coverNext,
                                                        onSwipePrevious = coverPrevious,
                                                        modifier = Modifier.fillMaxSize().onGloballyPositioned(placeEdge),
                                                    )

                                                style == PlayerStyle.VINYL ->
                                                    VinylPane(
                                                        current,
                                                        state.isPlaying,
                                                        onSwipeNext = coverNext,
                                                        onSwipePrevious = coverPrevious,
                                                        animate = !state.ui.reduceAnimation,
                                                        musicVideo = styleVideo,
                                                        videoSurface = inlineVideo
                                                    )

                                                style == PlayerStyle.CASSETTE ->
                                                    CassettePane(
                                                        current,
                                                        state.isPlaying,
                                                        progress = { if (state.durationMs > 0) position() / state.durationMs.toFloat() else 0f },
                                                        onSwipeNext = coverNext,
                                                        onSwipePrevious = coverPrevious,
                                                        animate = !state.ui.reduceAnimation,
                                                        musicVideo = styleVideo,
                                                        videoSurface = inlineVideo,
                                                    )

                                                style == PlayerStyle.HALO ->
                                                    HaloPane(
                                                        current,
                                                        state.isPlaying,
                                                        onSwipeNext = coverNext,
                                                        onSwipePrevious = coverPrevious,
                                                        animate = !state.ui.reduceAnimation,
                                                        musicVideo = styleVideo,
                                                        videoSurface = inlineVideo
                                                    )

                                                style == PlayerStyle.POLAROID ->
                                                    PolaroidPane(
                                                        current,
                                                        state.isPlaying,
                                                        onSwipeNext = coverNext,
                                                        onSwipePrevious = coverPrevious,
                                                        animate = !state.ui.reduceAnimation,
                                                        musicVideo = styleVideo,
                                                        videoSurface = inlineVideo
                                                    )

                                                else ->
                                                    ArtworkPane(
                                                        current,
                                                        state.isPlaying,
                                                        onSwipeNext = coverNext,
                                                        onSwipePrevious = coverPrevious,
                                                        moving = state.ui.movingCover && !state.ui.reduceAnimation,
                                                        artworkMotion = artworkMotion,
                                                        change = if (state.ui.reduceAnimation) com.sonora.data.settings.CoverChange.FADE else state.ui.coverChange,
                                                        index = state.currentIndex,
                                                        onSeekBy = seekBy.takeIf { state.ui.doubleTapSeek },
                                                        glow = state.ui.coverGlow && !state.ui.reduceAnimation && !amoled && !apple,
                                                        position = position,
                                                        video = state.coverVideo,
                                                        musicVideo = styleVideo,
                                                        videoSurface = inlineVideo,
                                                        canvasShowing = canvasBehind,
                                                        corner = state.ui.coverCornerDp.dp,
                                                    )
                                            }
                                        }
                                        // The layout's own cover: kept built under the video's box while it morphs,
                                        // faded out as the box leaves it, shown again as the box lands back on it.
                                        if (styleCoverBuilt) Box(
                                            Modifier.matchParentSize().graphicsLayer {
                                                alpha = if (videoBox) 1f - videoMorph.value else 1f
                                            },
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            if (state.ui.doubleTapSeek && !ownTaps) SeekTaps(
                                                seekBy,
                                                1f,
                                                Modifier.matchParentSize()
                                            ) { design() } else design()
                                        }
                                        // The video's pane: built as soon as the song has a video and kept warm and measured under the cover.
                                        if (!landscape && (state.videoAvailable || videoBox)) {
                                            val videoPane: @Composable () -> Unit = {
                                                VideoCoverPane(
                                                    current.thumbnailUrl,
                                                    aspect = videoPage?.aspect ?: 0f,
                                                    showVideo = videoTakeover,
                                                    morph = { videoMorph.value },
                                                    coverCorner = state.ui.coverCornerDp.dp,
                                                    boxCorner = videoBoxCorner(fullStyle, state.ui.coverCornerDp.dp),
                                                    edgeToEdge = fullStyle,
                                                    edgeCover = edgeCoverAt,
                                                    isPlaying = state.isPlaying,
                                                    animate = !state.ui.reduceAnimation,
                                                    onSwipeNext = coverNext,
                                                    onSwipePrevious = coverPrevious,
                                                    modifier = Modifier.fillMaxSize()
                                                        .then(if (fullStyle) Modifier.onGloballyPositioned(placeEdge) else Modifier)
                                                        .graphicsLayer { alpha = if (videoBox) 1f else 0f },
                                                    ready = videoReady,
                                                    onBox = { box ->
                                                        // Only its place at rest: not scaled down under the lists, nor carried by a finger.
                                                        if (!hidden && !flight.active && coverLift == 0f && dragOffset == 0f) videoBoxAt[0] = box
                                                    },
                                                    onPictureInPicture = actions.pictureInPicture.takeIf { PictureInPicture.buttonShown(state.videoMode, it != null) },
                                                    onFullScreen = openFullScreen,
                                                    grow = state.ui.videoGrow,
                                                    growBleed = 24.dp,
                                                    moving = state.ui.movingCover && !state.ui.reduceAnimation,
                                                    artworkMotion = artworkMotion,
                                                    picture = boxPicture,
                                                )
                                            }
                                            if (state.ui.doubleTapSeek && videoBox) SeekTaps(
                                                seekBy, 1f, Modifier.matchParentSize(),
                                                // The video's box, shorter than the square the cover takes.
                                                area = { videoBoxAt[0] },
                                                areaCorner = videoBoxCorner(fullStyle, state.ui.coverCornerDp.dp),
                                            ) { videoPane() } else videoPane()
                                        }
                                    }
                                    if (state.videoAvailable) {
                                        Spacer(Modifier.height(14.dp))
                                        Box(Modifier.fillMaxWidth()) {
                                            SongVideoToggle(
                                                state.videoMode,
                                                actions.setVideoMode,
                                                Modifier.align(Alignment.Center)
                                                    .swipeRegion(swipeRegions, "song/video toggle", on = pane == Pane.COVER)
                                                    .onGloballyPositioned {
                                                        // Its place at rest, for the flight overlay to draw
                                                        // it over the flying cover: captured only while it
                                                        // sits at home, like the title's.
                                                        if (!hidden && !flight.active && coverLift == 0f && dragOffset == 0f) toggleHome =
                                                            it.boundsInRoot()
                                                    }
                                                    .graphicsLayer {
                                                        alpha = if (flight.active && toggleHome != null) 0f else 1f
                                                    },
                                                isEpisode = isEpisode
                                            )
                                            // The small window and the whole screen ride on the
                                            // picture itself now, in the cover pane.
                                        }
                                    }
                                    Spacer(Modifier.height(16.dp))
                                    TitleRow(
                                        current,
                                        isLiked,
                                        onLike = { LibraryStore.setLiked(current, !isLiked) },
                                        onMore = { showMenu = true },
                                        Modifier
                                            .swipeRegion(swipeRegions, "title", on = pane == Pane.COVER)
                                            .onGloballyPositioned {
                                                // During a return flight the title keeps reporting where it lives now: the layout can have changed while a list was up (the Canvas-away strip coming...
                                                if (!hidden && (!flight.active || (!flight.toSmall && !flight.following)) && coverLift == 0f && dragOffset == 0f) bigTitle =
                                                    it.boundsInRoot()
                                            }
                                            .graphicsLayer {
                                                alpha =
                                                    if (flight.active && bigTitle != null) 0f else 1f
                                            },
                                    )
                                    // With the controls away over a Canvas, the title sits a little up from the bottom edge  -
                                    // unless the lyric line is staying behind under it (canvasLyricsLine): then the
                                    // line takes the foot's place, at the exact distance it had before the slide.
                                    val lyricLineStays = controlsAway && state.ui.lyricsPreview &&
                                            ((state.canvasVideo != null && !state.videoMode && state.ui.canvasLyricsLine) || (state.videoMode && state.ui.videoLyricsLine)) &&
                                            ((state.lyrics as? LyricsState.Found)?.lyrics is com.sonora.data.lyrics.Lyrics.Synced || state.lyrics is LyricsState.Loading)
                                    val footRoom by androidx.compose.animation.core.animateDpAsState(
                                        if (controlsHidden && !lyricLineStays) CANVAS_TITLE_FOOT else 0.dp,
                                        if (controlsHidden) tween(520, easing = FastOutSlowInEasing) else spring(dampingRatio = 0.9f, stiffness = 380f),
                                        label = "canvasFoot",
                                    )
                                    Spacer(Modifier.height(footRoom))
                                } else {
                                    Row(
                                        Modifier.fillMaxWidth().padding(vertical = 8.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Artwork(
                                            current.thumbnailUrl.artworkAt(ROW_ART_PX),
                                            Modifier.size(64.dp)
                                                // Not while parked out of sight: that place isn't where it shows.
                                                .onGloballyPositioned {
                                                    if (!hidden) {
                                                        smallCover =
                                                            it.boundsInRoot(); flight.lastSmall =
                                                            smallCover
                                                    }
                                                }
                                                .graphicsLayer { alpha = if (flight.active) 0f else 1f }
                                                .clip(AppShapes.small)
                                                .clickable(onClickLabel = "Show the cover") { expandCover() },
                                            AppShapes.small,
                                        )
                                        Spacer(Modifier.width(14.dp))
                                        Row(
                                            Modifier.weight(1f).graphicsLayer {
                                                alpha =
                                                    if (flight.active && bigTitle != null) 0f else 1f
                                            }, verticalAlignment = Alignment.CenterVertically
                                        ) {
                                            TitleRow(
                                                current,
                                                isLiked,
                                                onLike = { LibraryStore.setLiked(current, !isLiked) },
                                                onMore = { showMenu = true },
                                                compact = true,
                                                wrapTitle = docked,
                                                onTap = { expandCover() },
                                            )
                                        }
                                    }
                                    // Between lyrics and queue the new list slides up from below on a soft spring while the old one lifts a little and fades, under a still header.
                                    val list = pane.takeIf { it != Pane.COVER }
                                        ?: if (flight.following) returnPane?.let {
                                            runCatching {
                                                Pane.valueOf(
                                                    it
                                                )
                                            }.getOrNull()
                                        }?.takeIf { it != Pane.COVER } ?: Pane.QUEUE
                                        else runCatching { Pane.valueOf(lastList) }.getOrDefault(Pane.LYRICS)
                                    val toQueue =
                                        remember { androidx.compose.animation.core.Animatable(if (list == Pane.QUEUE) 1f else 0f) }
                                    LaunchedEffect(list, state.ui.reduceAnimation) {
                                        val target = if (list == Pane.QUEUE) 1f else 0f
                                        if (state.ui.reduceAnimation) toQueue.snapTo(target)
                                        else toQueue.animateTo(
                                            target,
                                            spring(
                                                dampingRatio = 1f,
                                                stiffness = 320f,
                                                visibilityThreshold = 0.001f
                                            )
                                        )
                                    }
                                    var lyricsBuilt by remember { mutableStateOf(list == Pane.LYRICS) }
                                    var queueBuilt by remember { mutableStateOf(list == Pane.QUEUE) }
                                    if (list == Pane.LYRICS) lyricsBuilt = true else queueBuilt = true
                                    // The other one is built a moment after this view opens, out of sight, so the first switch to it is as smooth as the rest.
                                    LaunchedEffect(Unit) {
                                        delay(200); lyricsBuilt = true; queueBuilt = true
                                    }
                                    Box(Modifier.weight(1f).fillMaxWidth()) {
                                        for (shown in listOf(Pane.LYRICS, Pane.QUEUE)) {
                                            if (!(if (shown == Pane.LYRICS) lyricsBuilt else queueBuilt)) continue
                                            val queueSide = shown == Pane.QUEUE
                                            Column(
                                                Modifier.fillMaxSize()
                                                    // The one in view is on top, and takes the touches.
                                                    .zIndex(if (shown == list) 1f else 0f)
                                                    .graphicsLayer {
                                                        val q = toQueue.value
                                                        val inView = if (queueSide) q else 1f - q
                                                        alpha = inView
                                                        // Faded per draw, not through a buffer the size of the pane,
                                                        // which would cut the blurred lines off at the page margin.
                                                        compositingStrategy =
                                                            androidx.compose.ui.graphics.CompositingStrategy.ModulateAlpha
                                                        // The queue sits below the lyrics: going to it, the lyrics lift a little as the queue rises in; coming back, the reverse.
                                                        translationY =
                                                            if (queueSide) size.height * 0.18f * (1f - q) else -size.height * 0.06f * q
                                                    },
                                            ) {
                                                if (shown == Pane.LYRICS) {
                                                    // Parked behind the cover, the lyrics follow once a second rather than drawing every frame; they stay on their line, so coming in needs no scroll.
                                                    val parkedNow by androidx.compose.runtime.rememberUpdatedState(
                                                        hidden
                                                    )
                                                    val lyricsClock = remember(lyricsPosition) {
                                                        { if (parkedNow) lyricsPosition() / HIDDEN_LYRICS_STEP_MS * HIDDEN_LYRICS_STEP_MS else lyricsPosition() }
                                                    }
                                                    LyricsView(
                                                        state.lyrics,
                                                        lyricsClock,
                                                        onSeek = {
                                                            actions.seekTo(
                                                                (it - offsetMs).coerceAtLeast(
                                                                    0
                                                                )
                                                            )
                                                        },
                                                        modifier = Modifier.weight(1f).fillMaxWidth()
                                                            .nestedScroll(lyricsScroll)
                                                            .focusIn(!state.ui.reduceAnimation),
                                                        reach = listLyrics,
                                                        synced = state.ui.syncedLyrics,
                                                        blur = state.ui.blurLyrics,
                                                        shareSong = current,
                                                        shareCanvas = state.canvasVideo,
                                                        shareMotion = state.coverVideo,
                                                        shareOffsetMs = offsetMs,
                                                        onSyncLine = syncLine,
                                                        playing = lyricsPlaying,
                                                        seeks = lyricsSeeks,
                                                        controlsVisible = !controlsHidden,
                                                    )
                                                } else {
                                                    Text(
                                                        com.sonora.ui.theme.tr("Queue"),
                                                        style = MaterialTheme.typography.titleLarge,
                                                        fontWeight = FontWeight.Bold,
                                                        modifier = Modifier.padding(vertical = 8.dp)
                                                    )
                                                    QueuePane(
                                                        queue = state.queue,
                                                        currentIndex = state.currentIndex,
                                                        upNext = state.upNext,
                                                        isPlaying = state.isPlaying,
                                                        shuffle = state.shuffle,
                                                        smartShuffle = state.shuffleMode == com.sonora.playback.ShuffleMode.SMART,
                                                        shuffled = state.shuffleMode == com.sonora.playback.ShuffleMode.ON && !state.shuffle,
                                                        onPlayIndex = actions.playIndex,
                                                        onRemoveIndex = actions.removeIndex,
                                                        onMove = actions.moveIndex,
                                                        onClearUpNext = actions.clearUpNext,
                                                        modifier = Modifier.weight(1f).fillMaxWidth(),
                                                        appleWords = apple,
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        // Not clipped: a blurred lyric line spreads past the page's side margin.
                        Box(
                            Modifier.weight(1f).fillMaxWidth()
                                .swipeRegion(
                                    swipeRegions,
                                    when {
                                        pane != Pane.COVER -> pane.name.lowercase()
                                        style == PlayerStyle.LYRICS_FIRST -> "lyrics"
                                        else -> "cover page"
                                    },
                                )
                                .onGloballyPositioned { paneCoords = it }) {
                            val switchDp = with(LocalDensity.current) { 26.dp.toPx() }
                            // The cover page: only while it's in sight, so its cover reports its own place.
                            val coverHidden = outerPane != Pane.COVER && listsFull
                            if (outerPane == Pane.COVER || !listsFull || fullStyle) {
                                Box(
                                    Modifier.fillMaxSize()
                                        .zIndex(if (outerPane == Pane.COVER) 1f else 0f)
                                        // On top, the cover page is where every touch on it lands, also where it has nothing of its own: the lists are laid out under it for a few frames aft...
                                        .then(if (outerPane == Pane.COVER) Modifier.pointerInput(Unit) { holdTouches() } else Modifier)
                                        // Kept built under the lists but out of reach: no touches, nothing read out.
                                        .then(if (coverHidden) Modifier.clearAndSetSemantics { } else Modifier)
                                        .padding(top = if (docked) 0.dp else STATUS_ROOM)
                                        .graphicsLayer {
                                            val v = paneProgress()
                                            alpha = (1f - v * 1.6f).coerceIn(0f, 1f)
                                            val sc = 1f - 0.06f * v
                                            scaleX = sc
                                            scaleY = sc
                                            // Faded through a layer, the page would be cut to its own box, and the
                                            // glow spilling above the cover would end in a straight line.
                                            compositingStrategy =
                                                androidx.compose.ui.graphics.CompositingStrategy.ModulateAlpha
                                        },
                                ) { paneBody(Pane.COVER, coverHidden) }
                            }
                            // The lists: built once, then parked far off to the side while the cover is up,
                            // so they never take its touches or cost a frame when they come in.
                            if (listsBuilt) {
                                val parked = listsWarmed && outerPane == Pane.COVER && !flight.following && listsGone
                                Box(
                                    Modifier.fillMaxSize()
                                        .zIndex(if (outerPane == Pane.COVER) 0f else 1f)
                                        // Up, the lists are where every touch on them lands, also between their parts (the gap under the header, around the Queue heading): the cover page ke...
                                        .then(if (outerPane != Pane.COVER) Modifier.pointerInput(Unit) { holdTouches() } else Modifier)
                                        .offset {
                                            if (parked) androidx.compose.ui.unit.IntOffset(
                                                100_000,
                                                0
                                            ) else androidx.compose.ui.unit.IntOffset.Zero
                                        }
                                        .graphicsLayer {
                                            val v = paneProgress()
                                            alpha = ((v - 0.4f) / 0.6f).coerceIn(0f, 1f)
                                            // Unseen under the cover page (laid out there for a few frames after they're built), nothing of them reaches out of the cover page's box, which takes...
                                            val hidden = outerPane == Pane.COVER && v <= 0f
                                            translationY = if (hidden) 0f else (1f - v) * switchDp
                                            clip = hidden
                                            compositingStrategy =
                                                androidx.compose.ui.graphics.CompositingStrategy.ModulateAlpha
                                        },
                                ) { paneBody(Pane.LYRICS, parked) }
                            }
                        }

                        val synced =
                            (state.lyrics as? LyricsState.Found)?.lyrics as? com.sonora.data.lyrics.Lyrics.Synced
                        // Lyrics are timed against the song shifted by the offset; the bar is the song's own time.
                        val choruses = remember(synced, offsetMs) { synced?.let { com.sonora.data.lyrics.SongParts.choruses(it).map { ms -> ms - offsetMs } }.orEmpty() }
                        val marks = remember(synced, offsetMs) { synced?.let { com.sonora.data.lyrics.SongParts.marks(it).map { ms -> ms - offsetMs } }.orEmpty() }
                        val watch = chorusWatch(state.ui.skipToChorus, choruses.isNotEmpty(), controlsHidden, state.isPlaying)
                        val nextChorus by androidx.compose.runtime.produceState<Long?>(null, choruses, watch) {
                            when (watch) {
                                ChorusWatch.OFF -> value = null
                                ChorusWatch.HOLD -> Unit
                                ChorusWatch.ON_MOVE ->
                                    androidx.compose.runtime.snapshotFlow { com.sonora.data.lyrics.SongParts.nextChorus(choruses, position()) }
                                        .collect { value = it }
                                ChorusWatch.POLL -> while (true) {
                                    // Waits on a frame, so it stops with the screen off or the app out of sight.
                                    androidx.compose.runtime.withFrameMillis { }
                                    value = com.sonora.data.lyrics.SongParts.nextChorus(choruses, position())
                                    kotlinx.coroutines.delay(500)
                                }
                            }
                        }
                        // The song's lyric line.
                        AnimatedVisibility(
                            pane != Pane.LYRICS && pane != Pane.QUEUE && state.ui.lyricsPreview && !(pane == Pane.COVER && style == PlayerStyle.LYRICS_FIRST) && (!controlsHidden || (controlsAway && ((state.canvasVideo != null && !state.videoMode && state.ui.canvasLyricsLine) || (state.videoMode && state.ui.videoLyricsLine)))),
                            enter = expandVertically(
                                spring(
                                    dampingRatio = 0.9f,
                                    stiffness = 380f
                                ), expandFrom = Alignment.Bottom
                            ) + slideInVertically(
                                spring(
                                    dampingRatio = 0.9f,
                                    stiffness = 380f
                                )
                            ) { it / 2 } + fadeIn(tween(220)),
                            exit = shrinkVertically(
                                tween(520, easing = FastOutSlowInEasing),
                                shrinkTowards = Alignment.Bottom
                            ) + slideOutVertically(
                                tween(
                                    520,
                                    easing = FastOutSlowInEasing
                                )
                            ) { it / 2 } + fadeOut(tween(360)),
                        ) {
                            LyricPreview(
                                state.lyrics,
                                lyricsPosition,
                                onOpen = { toggle(Pane.LYRICS) },
                                Modifier.padding(top = 4.dp),
                                plain = apple,
                                playing = state.isPlaying
                            )
                        }
                        // Lyrics with nothing in the way: a few seconds untouched while they
                        // play, and the controls slide down out of sight.
                        AnimatedVisibility(
                            !controlsHidden,
                            enter = expandVertically(
                                spring(dampingRatio = 0.9f, stiffness = 380f),
                                expandFrom = Alignment.Top
                            ) + slideInVertically(
                                spring(
                                    dampingRatio = 0.9f,
                                    stiffness = 380f
                                )
                            ) { it / 2 } + fadeIn(tween(220)),
                            exit = shrinkVertically(
                                tween(520, easing = FastOutSlowInEasing),
                                shrinkTowards = Alignment.Top
                            ) + slideOutVertically(
                                tween(
                                    520,
                                    easing = FastOutSlowInEasing
                                )
                            ) { it / 2 } + fadeOut(tween(360)),
                        ) {
                            Column {
                                Row(
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    AnimatedVisibility(
                                        state.ui.skipToChorus && nextChorus != null,
                                        enter = fadeIn() + expandHorizontally(),
                                        exit = fadeOut() + shrinkHorizontally()
                                    ) {
                                        SkipToChorus {
                                            nextChorus?.let {
                                                actions.seekTo(
                                                    (it - 250).coerceAtLeast(
                                                        0
                                                    )
                                                )
                                            }
                                        }
                                    }
                                }
                                Spacer(Modifier.height(8.dp))
                                // The line at a point of the song, for the bubble shown while the bar is dragged.
                                val lyricAt: ((Long) -> String?)? =
                                    if (state.ui.lyricScrubPreview && synced != null) {
                                        { ms -> synced.lines.lastOrNull { it.startMs <= ms + offsetMs }?.text?.takeIf { it.isNotBlank() } }
                                    } else null
                                // The queue gets the room: the seek bar, the buttons and the volume
                                // slide down out of the way while it's open, and come back with it.
                                AnimatedVisibility(
                                    pane != Pane.QUEUE,
                                    enter = expandVertically(
                                        spring(
                                            dampingRatio = 0.9f,
                                            stiffness = 380f
                                        ), expandFrom = Alignment.Bottom
                                    ) + slideInVertically(
                                        spring(
                                            dampingRatio = 0.9f,
                                            stiffness = 380f
                                        )
                                    ) { it / 2 } + fadeIn(tween(220)),
                                    exit = shrinkVertically(
                                        tween(520, easing = FastOutSlowInEasing),
                                        shrinkTowards = Alignment.Bottom
                                    ) + slideOutVertically(
                                        tween(
                                            520,
                                            easing = FastOutSlowInEasing
                                        )
                                    ) { it / 2 } + fadeOut(tween(360)),
                                ) {
                                    Column {
                                        SeekBar(
                                            position,
                                            buffered,
                                            state.durationMs,
                                            onSeek = actions.seekTo,
                                            modifier = Modifier.swipeRegion(swipeRegions, "seek bar"),
                                            wavy = state.ui.wavySeekbar && !state.ui.reduceAnimation && !apple,
                                            playing = state.isPlaying,
                                            lyricAt = lyricAt,
                                            marks = marks,
                                            visualizer = state.ui.seekbarWaveform && !state.ui.wavySeekbar && !apple,
                                            quality = {
                                                if (state.ui.sourcePill) SourceQualityBadge(
                                                    current.videoId,
                                                    state.audioFormat,
                                                    onClick = { showSignal = true })
                                            })
                                        if (state.ui.statsForNerds) {
                                            Box(
                                                Modifier.fillMaxWidth()
                                                    .clickable { showSignal = true }) {
                                                NerdStatsLine(
                                                    state.audioFormat
                                                )
                                            }
                                        }
                                        PlayerControls(
                                            modifier = Modifier.swipeRegion(swipeRegions, "transport buttons"),
                                            isPlaying = state.isPlaying,
                                            isBuffering = state.isBuffering,
                                            hasNext = state.hasNext,
                                            onTogglePlay = actions.togglePlay,
                                            onNext = actions.next,
                                            onPrevious = actions.previous,
                                            // Apple Music's bare glyphs, whatever buttons are chosen for the other layouts.
                                            style = if (apple) com.sonora.data.settings.ControlStyle.BLOOM else state.ui.controlStyle,
                                            animate = !state.ui.reduceAnimation && state.loadingMessage?.startsWith(
                                                "Offline"
                                            ) != true,
                                            progress = { if (state.durationMs > 0) position() / state.durationMs.toFloat() else 0f },
                                            onRewind10 = if (isEpisode) {
                                                { actions.seekTo((position() - 10_000L).coerceAtLeast(0L)) }
                                            } else null,
                                            onFastForward30 = if (isEpisode) {
                                                {
                                                    actions.seekTo(
                                                        (position() + 30_000L).coerceAtMost(
                                                            state.durationMs.coerceAtLeast(0L)
                                                        )
                                                    )
                                                }
                                            } else null,
                                        )
                                        if (!state.ui.hideVolumeBar && !minimal && roomy) VolumeBar(
                                            Modifier.padding(vertical = 4.dp).swipeRegion(swipeRegions, "volume")
                                        )
                                    }
                                }
                                Spacer(Modifier.height(10.dp))
                                // The pill's segments are the queue capsule's width; on a screen too narrow
                                // for three of those between the Lyrics and Queue buttons, they narrow to fit.
                                androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth().swipeRegion(swipeRegions, "bottom row")) {
                                    val segments = maxOf(
                                        3,
                                        listOf(
                                            !apple,
                                            true,
                                            state.ui.commentsButton,
                                            apple
                                        ).count { it })
                                    val segmentWidth =
                                        pillSegmentWidth(maxWidth - 52.dp * 2 - 16.dp, segments)
                                    androidx.compose.runtime.CompositionLocalProvider(
                                        LocalPillSegmentWidth provides segmentWidth
                                    ) {
                                        Row(
                                            Modifier.fillMaxWidth(),
                                            verticalAlignment = Alignment.CenterVertically
                                        ) {
                                            GlassToggle(
                                                PlayerIcons.Lyrics,
                                                "Lyrics",
                                                pane == Pane.LYRICS,
                                                { toggle(Pane.LYRICS) })
                                            // One pill that morphs between sleep and output, and the queue's modes.
                                            val inQueueNow = pane == Pane.QUEUE
                                            MorphPill(
                                                second = inQueueNow,
                                                animate = !state.ui.reduceAnimation,
                                                // Between the cover and the queue, on the cover's own clock (the finger's
                                                // while a swipe carries it), so the pill changes as the cover moves
                                                // rather than in a second animation after it lands.
                                                progress = {
                                                    val queueSide = when {
                                                        pane == Pane.QUEUE -> true
                                                        pane == Pane.LYRICS -> false
                                                        flight.following -> (returnPane
                                                            ?: Pane.QUEUE.name) == Pane.QUEUE.name

                                                        else -> lastList == Pane.QUEUE.name
                                                    }
                                                    if (queueSide && (flight.active || listsShown.isRunning)) paneProgress() else null
                                                },
                                                // In the Material look both sets sit in one solid tonal pill.
                                                firstFill = if (com.sonora.ui.theme.expressiveLook()) MaterialTheme.colorScheme.surfaceContainerHighest else Color.White.copy(alpha = 0.14f),
                                                secondFill = if (com.sonora.ui.theme.expressiveLook()) MaterialTheme.colorScheme.surfaceContainerHighest else MaterialTheme.colorScheme.surfaceContainerHigh,
                                                // The Poster layout's clear glass, as on the buttons by the title.
                                                glass = com.sonora.ui.components.posterLayout(),
                                                modifier = Modifier.weight(1f),
                                                first = { enabled ->
                                                    // Its two halves split by a hairline; the fill is the morphing one behind.
                                                    // Rounded by the morphing pill's own outline, so its lit end buttons reach that edge.
                                                    Row(
                                                        Modifier.height(52.dp),
                                                        verticalAlignment = Alignment.CenterVertically
                                                    ) {
                                                        // Each half is the button: a press fills the half, not a circle round the icon.
                                                        // Apple Music's has where it's playing, then who's listening with you.
                                                        if (!apple) {
                                                            PillButton(
                                                                ImageVector.vectorResource(
                                                                    AppIcons.BedtimeOutline
                                                                ),
                                                                "Sleep timer",
                                                                sleepLabel != null,
                                                                { showSleep = true },
                                                                enabled = enabled
                                                            )
                                                            androidx.compose.material3.VerticalDivider(
                                                                Modifier.height(30.dp),
                                                                color = Color.White.copy(alpha = 0.18f)
                                                            )
                                                        }
                                                        PillButton(
                                                            outputRoute.icon,
                                                            "Audio output",
                                                            // Headphones only change the icon; lit up is for casting, a session to notice.
                                                            outputRoute == OutputRoute.CAST,
                                                            { showOutput = true },
                                                            enabled = enabled,
                                                        )
                                                        if (state.ui.commentsButton) {
                                                            androidx.compose.material3.VerticalDivider(
                                                                Modifier.height(30.dp),
                                                                color = Color.White.copy(alpha = 0.18f)
                                                            )
                                                            PillButton(
                                                                ImageVector.vectorResource(
                                                                    AppIcons.Chat
                                                                ),
                                                                "Comments",
                                                                showComments,
                                                                { showComments = true },
                                                                enabled = enabled
                                                            )
                                                        }
                                                        if (apple) {
                                                            val room by Together.room.collectAsState()
                                                            androidx.compose.material3.VerticalDivider(
                                                                Modifier.height(30.dp),
                                                                color = Color.White.copy(alpha = 0.18f)
                                                            )
                                                            PillButton(
                                                                ImageVector.vectorResource(
                                                                    AppIcons.PersonOutline
                                                                ),
                                                                "Listen together",
                                                                room != null,
                                                                actions.openTogether,
                                                                enabled = enabled
                                                            )
                                                        }
                                                    }
                                                },
                                                secondContent = { enabled ->
                                                    ModesPill(
                                                        state.shuffleMode,
                                                        state.smartShuffleAvailable,
                                                        state.repeatMode,
                                                        actions.toggleShuffle,
                                                        actions.cycleRepeat,
                                                        filled = false,
                                                        enabled = enabled
                                                    )
                                                },
                                            )
                                            GlassToggle(
                                                ImageVector.vectorResource(AppIcons.FormatListBulleted),
                                                "Queue",
                                                pane == Pane.QUEUE,
                                                { toggle(Pane.QUEUE) })
                                        }
                                    }
                                }
                                val connectOn =
                                    com.sonora.data.connect.Connect.view.collectAsState().value != null
                                val playingOn =
                                    com.sonora.data.connect.Connect.controlling.collectAsState().value
                                        ?.let {
                                            com.sonora.i18n.Tr.f(
                                                "Playing on {0}",
                                                it.name.ifBlank { com.sonora.i18n.Tr.t("another device") })
                                        }
                                if (!minimal && roomy && (sleepLabel != null || !state.ui.hideOutputDevice || connectOn)) Row(
                                    Modifier.fillMaxWidth().padding(top = 10.dp, bottom = 6.dp),
                                    horizontalArrangement = Arrangement.Center,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    // With Connect on, the line opens where the sound goes, the person's other devices among it.
                                    Row(
                                        Modifier.clip(CircleShape)
                                            .then(if (connectOn) Modifier.clickable {
                                                showOutput = true
                                            } else Modifier)
                                            .padding(horizontal = 10.dp, vertical = 4.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        val tint =
                                            if (playingOn != null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
                                        if (connectOn) Icon(
                                            ImageVector.vectorResource(AppIcons.Devices),
                                            null,
                                            Modifier.size(16.dp).padding(end = 2.dp),
                                            tint = tint
                                        )
                                        if (connectOn) Spacer(Modifier.width(6.dp))
                                        Text(
                                            playingOn ?: sleepLabel
                                            ?: device.takeIf { !state.ui.hideOutputDevice }
                                            ?: com.sonora.i18n.Tr.t("Your devices"),
                                            style = MaterialTheme.typography.labelLarge,
                                            color = tint,
                                            textAlign = TextAlign.Center,
                                        )
                                    }
                                }
                            }
                        }
                        // With the controls away nothing is drawn in their place (a touch or a swipe
                        // down brings them back), so the lyrics run to the bottom of the screen.
                    }
                }
                // The cover on its way between the header and the full cover, over the rest.
                FlightScope {
                    val flying = flight.active
                    val from = if (flying) flight.from else bigCover()
                    // Before the header is back (a swipe still under the finger), where it was last.
                    val to = if (flying) flight.target(smallCover, bigCover()) else (smallCover
                        ?: flight.lastSmall)
                    if (from != null && to != null && (flying || flies)) {
                        // The video's box is wide and the header's cover square: flown between those two shapes, the still cover is scaled a different amount each way and st...
                        fun coverEnd(r: androidx.compose.ui.geometry.Rect) =
                            if (videoBox) {
                                val side = minOf(r.width, r.height)
                                val left = r.left + (r.width - side) / 2f
                                val top = r.top + (r.height - side) / 2f
                                androidx.compose.ui.geometry.Rect(left, top, left + side, top + side)
                            } else r
                        val artFrom = coverEnd(from)
                        val artTo = coverEnd(to)
                        // The big end's corners: none edge to edge, the video box's own, else the cover's.
                        val bigCorner = when {
                            videoBox -> videoBoxCorner(fullStyle, state.ui.coverCornerDp.dp).value
                            fullStyle -> 0f
                            else -> 28f
                        }
                        val origin =playerCoords?.takeIf { it.isAttached }?.positionInRoot()
                            ?: androidx.compose.ui.geometry.Offset.Zero
                        Box(
                            Modifier
                                .offset {
                                    if (flight.active) androidx.compose.ui.unit.IntOffset.Zero else androidx.compose.ui.unit.IntOffset(
                                        100_000,
                                        0
                                    )
                                }
                                .graphicsLayer { alpha = if (flight.active) 1f else 0f }
                                .then(if (flying) Modifier else Modifier.clearAndSetSemantics { }),
                        ) {
                            // Progress is read in the layer only: the finger or the runner, frame by frame.
                            com.sonora.ui.components.MorphBox(
                                current.thumbnailUrl.artworkAt(com.sonora.data.model.PLAYER_ART_PX),
                                current.thumbnailUrl.artworkAt(ROW_ART_PX),
                                artFrom, artTo,
                                p = { flight.progress },
                                startCornerDp = if (flight.toSmall) bigCorner else 10f,
                                endCornerDp = if (flight.toSmall) 10f else bigCorner,
                                origin = origin,
                                fullBleed = fullStyle && !videoBox,
                                contentModifier = if (flying) Modifier.testTag("pane-cover-flight") else Modifier,
                                artworkMotion = artworkMotion.takeIf { flying && state.ui.movingCover && !state.ui.reduceAnimation },
                                // The animated cover flies too, on the same player as the cover it leaves or lands on, so the still cover never shows for a moment on the way.
                                bigAlpha = if (canvasBehind || state.videoMode || videoBox) 0f else 1f,
                                overlay = state.coverVideo?.takeIf { flying && !canvasBehind && !state.videoMode && !fullStyle }
                                    ?.let { video ->
                                        {
                                            val quality = state.ui.motionQuality
                                            LoopingVideo(
                                                video.url,
                                                state.isPlaying,
                                                Modifier.matchParentSize(),
                                                fallbackUrl = video.fallbackUrl,
                                                maxPx = quality.maxPx,
                                                maxBitrate = quality.maxBitrate
                                            )
                                        }
                                    },
                            )
                            // Drawn outside the player's own colours, so given them here: the title and its buttons changed colour as they flew.
                            bigTitle?.let { title -> CompositionLocalProvider(
                                LocalContentColor provides MaterialTheme.colorScheme.onSurface,
                                LocalBackdrop provides backdrop,
                                LocalHazeState provides null,
                            ) {
                                TitleFlight(
                                    current, isLiked, title,
                                    big = if (flight.toSmall || !flying) from else to,
                                    small = if (flight.toSmall || !flying) to else from,
                                    q = { flight.progress.let { if (flight.toSmall) it else 1f - it }.coerceIn(0f, 1f) },
                                    origin = origin,
                                    onLike = { LibraryStore.setLiked(current, !isLiked) },
                                    onMore = { showMenu = true },
                                )
                            } }
                            // The Song | Video switch belongs to the cover page and fades out with it, but the flying cover's dissolve must not cross it on the way: like the tit...
                            if (flying && !landscape && state.videoAvailable) toggleHome?.let { home ->
                                Box(
                                    Modifier
                                        .layout { measurable, _ ->
                                            val placeable = measurable.measure(androidx.compose.ui.unit.Constraints())
                                            layout(placeable.width, placeable.height) {
                                                placeable.place(
                                                    (home.left - origin.x).toInt(),
                                                    (home.top - origin.y).toInt(),
                                                )
                                            }
                                        }
                                        .graphicsLayer {
                                            alpha = (1f - paneProgress() * 1.6f).coerceIn(0f, 1f)
                                        },
                                ) {
                                    SongVideoToggle(state.videoMode, actions.setVideoMode, isEpisode = isEpisode)
                                }
                            }
                        }
                    }
                }
                // The grab pill and the "Playing from" line under it, drawn over everything, the flying cover included, so neither goes under the cover and pops back...
                if (!docked && !landscape) {
                    val pillColour = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.38f)
                    Column(
                        Modifier.fillMaxWidth()
                            .swipeRegion(swipeRegions, "top bar")
                            .windowInsetsPadding(WindowInsets.statusBarsIgnoringVisibility)
                            .padding(start = 24.dp, end = 24.dp, top = 6.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Box(
                            Modifier
                                .testTag("grab-handle")
                                .zIndex(1f)
                                .graphicsLayer {
                                    val p = headerIn.value
                                    alpha = p
                                    translationY =
                                        -10.dp.toPx() * (1f - p) + PILL_DRIFT.toPx() * paneProgress().coerceIn(
                                            0f,
                                            1f
                                        )
                                }
                                .size(width = 36.dp, height = 4.dp).clip(CircleShape)
                                .background(pillColour)
                                // Tapping the pill closes the player, without a ripple on it.
                                .clickable(
                                    interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                                    indication = null,
                                    onClick = actions.collapse,
                                ),
                        )
                        Box(
                            Modifier.fillMaxWidth().height(STATUS_ROOM)
                                // Kept built, parked aside over the lists so it takes none of their touches.
                                .offset {
                                    if (listsFull) androidx.compose.ui.unit.IntOffset(
                                        100_000,
                                        0
                                    ) else androidx.compose.ui.unit.IntOffset.Zero
                                }
                                // What rises past the top goes in under the pill.
                                .clipToBounds(),
                            contentAlignment = Alignment.Center,
                        ) {
                            Box(
                                Modifier.testTag("status-line").graphicsLayer {
                                    val v = paneProgress().coerceIn(0f, 1f)
                                    val tuck = v * v * (3f - 2f * v)
                                    // Opening the player: a beat after the pill, out from just under it.
                                    val opened = ((headerIn.value - 0.3f) / 0.7f).coerceIn(0f, 1f)
                                    transformOrigin = TransformOrigin(0.5f, 0f)
                                    translationY =
                                        -STATUS_ROOM.toPx() * 0.8f * tuck - 8.dp.toPx() * (1f - opened)
                                    val sc = 1f - 0.12f * tuck
                                    scaleX = sc
                                    scaleY = sc
                                    alpha = (1f - tuck * 0.7f) * opened
                                },
                            ) { statusLine() }
                        }
                    }
                }
            }

            if (videoFull != null && videoPage != null) {
                FullScreenVideo(
                    state, position, buffered, actions, videoPage,
                    liked = isLiked,
                    onLike = { LibraryStore.setLiked(current, !isLiked) },
                    commentsOpen = showComments,
                    onComments = { showComments = it },
                    entry = videoFull,
                    onExit = { videoFullName = null; showComments = false },
                )
            }

            // Winding down for the night: the whole player dims with the music.
            val windDown by com.sonora.playback.SleepTimer.windDown.collectAsState()
            // The add-on serving the playing song, if one is: the menu's quality row keys off it.
            val externalSource by com.sonora.data.NerdStats.externalSource.collectAsState()
            if (windDown > 0f) {
                Box(
                    Modifier.fillMaxSize()
                        .graphicsLayer { alpha = (windDown * 0.55f).coerceIn(0f, 0.55f) }
                        .background(Color.Black)
                )
            }
            if (showRemix) RemixSheet(onDismiss = { showRemix = false })
            if (showSpeed) PlaybackSpeedSheet(onDismiss = { showSpeed = false })
            if (showOutput) com.sonora.ui.cast.AudioOutputSheet(
                onDismiss = { showOutput = false },
                onCast = { showOutput = false; showCast = true },
                onPipeline = { showOutput = false; showSignal = true },
                onDevices = { showOutput = false; actions.openDevices() },
            )
            if (showCast) com.sonora.ui.cast.CastSheet(onDismiss = { showCast = false })
            if (showSleep) SleepTimerDialog(onDismiss = { showSleep = false })
            if (showComments && videoFull == null) CommentsSheet(current, onDismiss = { showComments = false })
            // Read in a scope of its own: the menu coming and going composes only itself.
            SheetSlot(menuOpen) {
                SongMenuSheet(
                    current,
                    onDismiss = { showMenu = false },
                    top = { close ->
                        // On an add-on's stream, the quality row is the way back to the original.
                        if (externalSource != null) {
                            MenuRow(
                                ImageVector.vectorResource(AppIcons.Restore),
                                "Revert to original"
                            ) { close(); PlaybackRequests.revertQuality() }
                        } else {
                            MenuRow(
                                ImageVector.vectorResource(AppIcons.HighQuality),
                                "Upgrade quality"
                            ) { close(); PlaybackRequests.upgradeQuality() }
                        }
                        // Always here: the Comments button setting only takes it out of the button pill.
                        MenuRow(
                            ImageVector.vectorResource(AppIcons.Chat),
                            "Comments"
                        ) { close(); showComments = true }
                    },
                    tools = { close ->
                        // Genre, release, the song's story and where else it is: About song, over the song sheet.
                        MenuRow(
                            ImageVector.vectorResource(AppIcons.Info),
                            "About song"
                        ) { close(); songSheet = SongSheetOpen.ABOUT }
                        if (!current.videoId.startsWith("local:")) MenuRow(
                            ImageVector.vectorResource(
                                AppIcons.People
                            ), "View credits"
                        ) { close(); showCredits = true }
                        MenuRow(
                            ImageVector.vectorResource(AppIcons.Route),
                            "Signal path"
                        ) { close(); showSignal = true }
                        MenuRow(
                            ImageVector.vectorResource(AppIcons.Groups),
                            "Listen together"
                        ) { close(); actions.openTogether() }
                        MenuRow(
                            ImageVector.vectorResource(AppIcons.Bedtime),
                            sleepLabel ?: "Sleep timer"
                        ) { close(); showSleep = true }
                        // Repeat is otherwise only in the queue's pill: here too, so it's found
                        // without opening the queue. Each tap moves it on: off, all, one, off.
                        MenuRow(
                            ImageVector.vectorResource(if (state.repeatMode == androidx.media3.common.Player.REPEAT_MODE_ONE) AppIcons.RepeatOne else AppIcons.Repeat),
                            when (state.repeatMode) {
                                androidx.media3.common.Player.REPEAT_MODE_OFF -> "Repeat all"
                                androidx.media3.common.Player.REPEAT_MODE_ALL -> "Repeat this song"
                                else -> "Turn repeat off"
                            }
                        ) { close(); actions.cycleRepeat() }
                        MenuRow(
                            ImageVector.vectorResource(AppIcons.Tune),
                            "Lyrics offset"
                        ) { close(); showOffset = true }
                        MenuRow(
                            ImageVector.vectorResource(AppIcons.Lyrics),
                            "Lyrics source"
                        ) { close(); showLyricsSource = true }
                        MenuRow(
                            if (state.ui.lyricsPreview) ImageVector.vectorResource(AppIcons.SubtitlesOff) else ImageVector.vectorResource(
                                AppIcons.Subtitles
                            ),
                            if (state.ui.lyricsPreview) "Hide lyrics preview" else "Show lyrics preview"
                        ) {
                            close()
                            AppSettings.updateUi { it.copy(lyricsPreview = !it.lyricsPreview) }
                        }
                        if (com.sonora.data.lyrics.Romanizer.available) {
                            MenuRow(
                                ImageVector.vectorResource(AppIcons.Translate),
                                if (lyricsSettings.romanize) "Hide romanized lyrics" else "Show romanized lyrics"
                            ) {
                                close()
                                AppSettings.updateLyrics { it.copy(romanize = !it.romanize) }
                            }
                        }
                        MenuRow(
                            ImageVector.vectorResource(AppIcons.Equalizer),
                            "Equalizer"
                        ) { close(); actions.openEqualizer() }
                        if (isEpisode) MenuRow(
                            ImageVector.vectorResource(AppIcons.Speed),
                            if (sound.speed != 1f) "Playback speed (%.2f×)".format(sound.speed) else "Playback speed"
                        ) { close(); showSpeed = true }
                        MenuRow(
                            ImageVector.vectorResource(AppIcons.GraphicEq),
                            "Remix"
                        ) { close(); showRemix = true }
                    },
                    end = { close ->
                        MenuRow(ImageVector.vectorResource(AppIcons.BugReport), "Copy log") {
                            close()
                            scope.launch {
                                val log = LogExport.recent()
                                clipboard.setPrimaryClip(ClipData.newPlainText("Sonora log", log))
                                com.sonora.data.Pills.done("Log copied", context)
                            }
                        }
                    },
                )
            }
            if (showOffset) LyricsOffsetDialog(
                current.videoId,
                autoOffsetMs,
                onDismiss = { showOffset = false })
            if (showLyricsSource) LyricsSourceDialog(
                current,
                state.durationMs,
                onDismiss = { showLyricsSource = false })
            if (songSheet != SongSheetOpen.CLOSED) {
                val menu = LocalSongMenu.current
                val uri = androidx.compose.ui.platform.LocalUriHandler.current
                val online = com.sonora.data.isYouTubeId(current.videoId)
                val sheetActions = remember(current, menu, online) {
                    SongSheetActions(
                        openArtist = menu?.viewArtistNamed?.takeIf { online }?.let { open -> { name: String -> open(current, name) } },
                        openAlbum = when {
                            menu == null || !online -> null
                            current.albumId != null -> ({ menu.openAlbum(current.albumId!!) })
                            menu.viewAlbum != null -> ({ menu.viewAlbum.invoke(current) })
                            else -> null
                        },
                        streamInfo = { showSignal = true },
                        allCredits = if (online) ({ showCredits = true }) else null,
                        openUrl = { url -> runCatching { uri.openUri(url) } },
                    )
                }
                SongInfoSheets(
                    current,
                    rememberSongInfo(current, state.durationMs),
                    sheetActions,
                    onDismiss = { songSheet = SongSheetOpen.CLOSED },
                    durationMs = state.durationMs,
                    startOnAbout = songSheet == SongSheetOpen.ABOUT,
                )
            }
            if (showCredits) CreditsSheet(current, onDismiss = { showCredits = false })
            if (showSignal) SignalPathDialog(
                state.audioFormat,
                onDismiss = { showSignal = false },
                song = current
            )
        }
    }
}

/** Shifts this song's lyrics earlier or later when they run out of step with the audio. */
