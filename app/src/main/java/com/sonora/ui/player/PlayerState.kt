package com.sonora.ui.player

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.sonora.data.model.Song
import com.sonora.data.settings.InterfaceSettings
import com.sonora.data.settings.SoundSettings
import com.sonora.data.settings.ThemeSettings
import com.sonora.playback.AudioFormatInfo
import com.sonora.ui.LyricsState
import com.sonora.ui.PlayerViewModel
import kotlinx.coroutines.delay

/** Refreshes playback position every frame while playing and visible. */
@Composable
fun rememberPlaybackPosition(vm: PlayerViewModel): () -> Long {
    val position = remember { mutableLongStateOf(vm.positionMs()) }
    LaunchedEffect(vm) {
        while (true) {
            if (vm.isPlaying.value) withFrameMillis { } else { com.sonora.playback.AppOnScreen.awaitShown(); delay(250) }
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
    val source: String? = null,
    val audioFormat: AudioFormatInfo? = null,
    val shuffleMode: com.sonora.playback.ShuffleMode = if (shuffle) com.sonora.playback.ShuffleMode.ON else com.sonora.playback.ShuffleMode.OFF,
    val smartShuffleAvailable: Boolean = false,
    val coverVideo: com.sonora.data.covers.AppleMotionArt.Motion? = null,
    val canvasVideo: String? = null,
    val loadingMessage: String? = null,
    val videoMode: Boolean = false,
    val videoAvailable: Boolean = false,
    val isLiveStation: Boolean = false,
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
    val openDevices: () -> Unit = {},
    val setVideoMode: (Boolean) -> Unit = {},
    val pictureInPicture: (() -> Unit)? = null,
    val clearUpNext: () -> Unit = {},
)

/** Rises on each manual seek so the lyrics clock takes jumps cleanly. */
@Composable
fun rememberSeekCount(vm: PlayerViewModel): () -> Long {
    val count = remember { mutableLongStateOf(0L) }
    LaunchedEffect(vm) { vm.seeks.collect { count.longValue++ } }
    return { count.longValue }
}

/** How the player keeps the "Skip to chorus" button's next chorus up to date. */
internal enum class ChorusWatch {
    OFF,
    HOLD,
    ON_MOVE,
    POLL,
}

internal fun chorusWatch(buttonOn: Boolean, hasChoruses: Boolean, controlsHidden: Boolean, playing: Boolean): ChorusWatch = when {
    !buttonOn || !hasChoruses -> ChorusWatch.OFF
    controlsHidden -> ChorusWatch.HOLD
    playing -> ChorusWatch.POLL
    else -> ChorusWatch.ON_MOVE
}

/** Hides a system bar while [hidden] holds, restoring it on dispose. */
@Composable
internal fun SystemBarHider(hidden: Boolean, type: Int) {
    val view = LocalView.current
    DisposableEffect(hidden) {
        var ctx: android.content.Context? = view.context
        while (ctx is android.content.ContextWrapper && ctx !is android.app.Activity) ctx =
            ctx.baseContext
        val window = (ctx as? android.app.Activity)?.window
        if (window == null || !hidden) return@DisposableEffect onDispose {}
        val bars = WindowCompat.getInsetsController(window, view)
        bars.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars.hide(type)
        onDispose { bars.show(type) }
    }
}
