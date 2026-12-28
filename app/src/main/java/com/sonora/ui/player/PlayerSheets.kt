package com.sonora.ui.player

import com.sonora.ui.theme.tabular
import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import com.sonora.ui.theme.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.sonora.data.LogExport
import com.sonora.data.model.Song
import com.sonora.data.settings.AppSettings
import com.sonora.data.settings.LyricsSettings
import com.sonora.data.settings.RemixPreset
import com.sonora.data.settings.ReverbLevel
import com.sonora.data.settings.SoundSettings
import com.sonora.playback.PlaybackRequests
import com.sonora.playback.SoundEffects
import com.sonora.ui.components.FloatingCard
import com.sonora.ui.components.LocalSongMenu
import com.sonora.ui.components.MenuRow
import com.sonora.ui.components.SheetButton
import com.sonora.ui.components.SheetTone
import com.sonora.ui.components.SongMenuSheet
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlin.math.roundToInt
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.vectorResource
import com.sonora.ui.theme.AppIcons

/**
 * Speed, pitch, reverb and bass, with one-tap presets. Changes apply live;
 * they're kept across restarts, and the player shows a pill while any are on.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun RemixSheet(onDismiss: () -> Unit) {
    val sound by AppSettings.sound.collectAsState()
    val reverbAvailable by SoundEffects.reverbAvailable.collectAsState()
    var linked by rememberSaveable { mutableStateOf(sound.speed == sound.pitch) }
    val preset = RemixPreset.matching(sound)

    FloatingCard(
        onDismiss = onDismiss,
        title = "Remix",
        icon = ImageVector.vectorResource(AppIcons.GraphicEq),
        subtitle = preset?.label ?: "Custom",
        contentPadding = PaddingValues(0.dp),
        expandable = true,
        fullFraction = 1f,
        fitContent = false,
        actions = {
            SheetButton("Reset", onClick = { AppSettings.updateSound { RemixPreset.NORMAL.sound } }, modifier = Modifier.weight(1f), enabled = !sound.isDefault)
            SheetButton("Done", onClick = onDismiss, modifier = Modifier.weight(1f), tone = SheetTone.Primary, closes = true)
        },
    ) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 14.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RemixPreset.entries.forEach { p ->
                    FilterChip(
                        selected = preset == p,
                        onClick = {
                            AppSettings.updateSound { p.sound }
                            linked = p.sound.speed == p.sound.pitch
                        },
                        label = { Text(p.label) },
                    )
                }
            }

            ValueSlider("Speed", sound.speed, 0.5f..2f, format = { "%.2f×".format(it) }) { v ->
                AppSettings.updateSound { if (linked) it.copy(speed = v, pitch = v) else it.copy(speed = v) }
            }
            ValueSlider("Pitch", sound.pitch, 0.5f..2f, format = { semitones(it) }) { v ->
                AppSettings.updateSound { if (linked) it.copy(speed = v, pitch = v) else it.copy(pitch = v) }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("Link pitch to speed", style = MaterialTheme.typography.bodyLarge)
                    Text("Like a turntable: slower sounds deeper", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Switch(linked, onCheckedChange = { on ->
                    linked = on
                    if (on) AppSettings.updateSound { it.copy(pitch = it.speed) }
                })
            }

            Text("Reverb", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(top = 12.dp))
            if (!reverbAvailable) Unsupported("This device doesn't offer a reverb effect.")
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ReverbLevel.entries.forEach { level ->
                    FilterChip(
                        selected = sound.reverb == level,
                        onClick = { AppSettings.updateSound { it.copy(reverb = level) } },
                        label = { Text(level.label) },
                    )
                }
            }

            ValueSlider("Bass boost", sound.bassBoost / 1000f, 0f..1f, format = { "${(it * 100).roundToInt()}%" }) { v ->
                AppSettings.updateSound { it.copy(bassBoost = (v * 1000).roundToInt()) }
            }

            Text("8D audio", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(top = 12.dp))
            Text("The sound circles slowly around your head. Best on headphones.", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                com.sonora.data.settings.EightD.entries.forEach { e ->
                    FilterChip(
                        selected = sound.eightD == e,
                        onClick = { AppSettings.updateSound { it.copy(eightD = e, space = if (e != com.sonora.data.settings.EightD.OFF) com.sonora.data.settings.Space3DSpeed.OFF else it.space) } },
                        label = { Text(e.label) },
                    )
                }
            }

            Text("3D sound", style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(top = 12.dp))
            Text("The music goes all the way round you: in front, overhead, behind and below. Best on headphones.", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                com.sonora.data.settings.Space3DSpeed.entries.forEach { e ->
                    FilterChip(
                        selected = sound.space == e,
                        onClick = { AppSettings.updateSound { it.copy(space = e, eightD = if (e != com.sonora.data.settings.Space3DSpeed.OFF) com.sonora.data.settings.EightD.OFF else it.eightD) } },
                        label = { Text(e.label) },
                    )
                }
            }
            Text(
                "Speed, pitch and bass work on every phone. Reverb uses Android's built-in effect, which some phones don't have.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(top = 8.dp, bottom = 16.dp),
            )
        }
    }
}

@Composable
private fun ValueSlider(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    format: (Float) -> String,
    onChange: (Float) -> Unit,
) {
    Column(Modifier.padding(top = 10.dp)) {
        Row {
            Text(label, style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f))
            Text(format(value), style = MaterialTheme.typography.labelLarge.tabular, color = MaterialTheme.colorScheme.primary)
        }
        Slider(value = value.coerceIn(range), onValueChange = { onChange(snap(it)) }, valueRange = range)
    }
}

/** Snap to two decimals, and onto 1.0 when close, so "normal" is easy to hit. */
private fun snap(v: Float): Float {
    val rounded = (v * 100).roundToInt() / 100f
    return if (kotlin.math.abs(rounded - 1f) < 0.03f) 1f else rounded
}

private fun semitones(pitch: Float): String {
    val st = 12 * kotlin.math.ln(pitch.toDouble()) / kotlin.math.ln(2.0)
    val r = (st * 10).roundToInt() / 10.0
    return when {
        r > 0 -> com.sonora.i18n.Tr.f("+{0} st", r)
        r < 0 -> com.sonora.i18n.Tr.f("{0} st", r)
        else -> "0 st"
    }
}

@Composable
private fun Unsupported(text: String) {
    Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
}

/**
 * Fast playback speed picker for podcasts and spoken audio: one-tap speed
 * presets (0.75x to 2x) and a fine-tune slider. Changes apply live to Media3/ExoPlayer.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun PlaybackSpeedSheet(onDismiss: () -> Unit) {
    val sound by AppSettings.sound.collectAsState()
    val presets = listOf(0.75f, 1f, 1.25f, 1.5f, 1.75f, 2f)

    FloatingCard(
        onDismiss = onDismiss,
        title = "Playback speed",
        icon = ImageVector.vectorResource(AppIcons.Speed),
        subtitle = "%.2f×".format(sound.speed),
        actions = {
            SheetButton("Reset", onClick = { AppSettings.updateSound { it.copy(speed = 1f) } }, modifier = Modifier.weight(1f), enabled = sound.speed != 1f)
            SheetButton("Done", onClick = onDismiss, modifier = Modifier.weight(1f), tone = SheetTone.Primary, closes = true)
        },
    ) {
        Column(
            Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                presets.forEach { s ->
                    val selected = kotlin.math.abs(sound.speed - s) < 0.02f
                    FilterChip(
                        selected = selected,
                        onClick = { AppSettings.updateSound { it.copy(speed = s) } },
                        label = { Text(if (s == 1f) "1× (Normal)" else "${s}×".replace(".0×", "×")) },
                    )
                }
            }

            ValueSlider("Fine tune", sound.speed, 0.5f..2.5f, format = { "%.2f×".format(it) }) { v ->
                AppSettings.updateSound { it.copy(speed = v) }
            }
        }
    }
}

@Composable
internal fun PlayerOverlaySheets(
    current: Song,
    state: PlayerUiState,
    sound: SoundSettings,
    isLiked: Boolean,
    isEpisode: Boolean,
    position: () -> Long,
    buffered: () -> Long,
    actions: PlayerActions,
    videoPage: VideoPage?,
    videoFull: FullScreenEntry?,
    onExitVideoFull: () -> Unit,
    sleepLabel: String?,
    lyricsSettings: LyricsSettings,
    autoOffsetMs: Long,
    clipboard: ClipboardManager,
    scope: CoroutineScope,
    menuOpen: MutableState<Boolean>,
    showRemix: Boolean,
    onShowRemix: (Boolean) -> Unit,
    showSpeed: Boolean,
    onShowSpeed: (Boolean) -> Unit,
    showOutput: Boolean,
    onShowOutput: (Boolean) -> Unit,
    showCast: Boolean,
    onShowCast: (Boolean) -> Unit,
    showSleep: Boolean,
    onShowSleep: (Boolean) -> Unit,
    showComments: Boolean,
    onShowComments: (Boolean) -> Unit,
    showOffset: Boolean,
    onShowOffset: (Boolean) -> Unit,
    showLyricsSource: Boolean,
    onShowLyricsSource: (Boolean) -> Unit,
    songSheet: SongSheetOpen,
    onSongSheet: (SongSheetOpen) -> Unit,
    showCredits: Boolean,
    onShowCredits: (Boolean) -> Unit,
    showSignal: Boolean,
    onShowSignal: (Boolean) -> Unit,
) {
    val context = LocalContext.current
    if (videoFull != null && videoPage != null) {
        FullScreenVideo(
            state, position, buffered, actions, videoPage,
            liked = isLiked,
            onLike = { com.sonora.data.library.LibraryStore.setLiked(current, !isLiked) },
            commentsOpen = showComments,
            onComments = onShowComments,
            entry = videoFull,
            onExit = onExitVideoFull,
        )
    }

    val windDown by com.sonora.playback.SleepTimer.windDown.collectAsState()
    val externalSource by com.sonora.data.NerdStats.externalSource.collectAsState()
    if (windDown > 0f) {
        Box(
            Modifier.fillMaxSize()
                .graphicsLayer { alpha = (windDown * 0.55f).coerceIn(0f, 0.55f) }
                .background(Color.Black),
        )
    }
    if (showRemix) RemixSheet(onDismiss = { onShowRemix(false) })
    if (showSpeed) PlaybackSpeedSheet(onDismiss = { onShowSpeed(false) })
    if (showOutput) com.sonora.ui.cast.AudioOutputSheet(
        onDismiss = { onShowOutput(false) },
        onCast = { onShowOutput(false); onShowCast(true) },
        onPipeline = { onShowOutput(false); onShowSignal(true) },
        onDevices = { onShowOutput(false); actions.openDevices() },
    )
    if (showCast) com.sonora.ui.cast.CastSheet(onDismiss = { onShowCast(false) })
    if (showSleep) SleepTimerDialog(onDismiss = { onShowSleep(false) })
    if (showComments && videoFull == null) CommentsSheet(current, onDismiss = { onShowComments(false) })
    // Read in a scope of its own: the menu coming and going composes only itself.
    SheetSlot(menuOpen) {
        SongMenuSheet(
            current,
            onDismiss = { menuOpen.value = false },
            top = { close ->
                if (externalSource != null) {
                    MenuRow(
                        ImageVector.vectorResource(AppIcons.Restore),
                        "Revert to original",
                    ) { close(); PlaybackRequests.revertQuality() }
                } else {
                    MenuRow(
                        ImageVector.vectorResource(AppIcons.HighQuality),
                        "Upgrade quality",
                    ) { close(); PlaybackRequests.upgradeQuality() }
                }
                MenuRow(
                    ImageVector.vectorResource(AppIcons.Chat),
                    "Comments",
                ) { close(); onShowComments(true) }
            },
            tools = { close ->
                MenuRow(
                    ImageVector.vectorResource(AppIcons.Info),
                    "About song",
                ) { close(); onSongSheet(SongSheetOpen.ABOUT) }
                if (!current.videoId.startsWith("local:")) MenuRow(
                    ImageVector.vectorResource(AppIcons.People),
                    "View credits",
                ) { close(); onShowCredits(true) }
                MenuRow(
                    ImageVector.vectorResource(AppIcons.Route),
                    "Signal path",
                ) { close(); onShowSignal(true) }
                MenuRow(
                    ImageVector.vectorResource(AppIcons.Groups),
                    "Listen together",
                ) { close(); actions.openTogether() }
                MenuRow(
                    ImageVector.vectorResource(AppIcons.Bedtime),
                    sleepLabel ?: "Sleep timer",
                ) { close(); onShowSleep(true) }
                MenuRow(
                    ImageVector.vectorResource(if (state.repeatMode == androidx.media3.common.Player.REPEAT_MODE_ONE) AppIcons.RepeatOne else AppIcons.Repeat),
                    when (state.repeatMode) {
                        androidx.media3.common.Player.REPEAT_MODE_OFF -> "Repeat all"
                        androidx.media3.common.Player.REPEAT_MODE_ALL -> "Repeat this song"
                        else -> "Turn repeat off"
                    },
                ) { close(); actions.cycleRepeat() }
                MenuRow(
                    ImageVector.vectorResource(AppIcons.Tune),
                    "Lyrics offset",
                ) { close(); onShowOffset(true) }
                MenuRow(
                    ImageVector.vectorResource(AppIcons.Lyrics),
                    "Lyrics source",
                ) { close(); onShowLyricsSource(true) }
                MenuRow(
                    if (state.ui.lyricsPreview) ImageVector.vectorResource(AppIcons.SubtitlesOff) else ImageVector.vectorResource(AppIcons.Subtitles),
                    if (state.ui.lyricsPreview) "Hide lyrics preview" else "Show lyrics preview",
                ) {
                    close()
                    AppSettings.updateUi { it.copy(lyricsPreview = !it.lyricsPreview) }
                }
                if (com.sonora.data.lyrics.Romanizer.available) {
                    MenuRow(
                        ImageVector.vectorResource(AppIcons.Translate),
                        if (lyricsSettings.romanize) "Hide romanized lyrics" else "Show romanized lyrics",
                    ) {
                        close()
                        AppSettings.updateLyrics { it.copy(romanize = !it.romanize) }
                    }
                }
                MenuRow(
                    ImageVector.vectorResource(AppIcons.Equalizer),
                    "Equalizer",
                ) { close(); actions.openEqualizer() }
                if (isEpisode) MenuRow(
                    ImageVector.vectorResource(AppIcons.Speed),
                    if (sound.speed != 1f) "Playback speed (%.2f×)".format(sound.speed) else "Playback speed",
                ) { close(); onShowSpeed(true) }
                MenuRow(
                    ImageVector.vectorResource(AppIcons.GraphicEq),
                    "Remix",
                ) { close(); onShowRemix(true) }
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
        onDismiss = { onShowOffset(false) },
    )
    if (showLyricsSource) LyricsSourceDialog(
        current,
        state.durationMs,
        onDismiss = { onShowLyricsSource(false) },
    )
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
                streamInfo = { onShowSignal(true) },
                allCredits = if (online) ({ onShowCredits(true) }) else null,
                openUrl = { url -> runCatching { uri.openUri(url) } },
            )
        }
        SongInfoSheets(
            current,
            rememberSongInfo(current, state.durationMs),
            sheetActions,
            onDismiss = { onSongSheet(SongSheetOpen.CLOSED) },
            durationMs = state.durationMs,
            startOnAbout = songSheet == SongSheetOpen.ABOUT,
        )
    }
    if (showCredits) CreditsSheet(current, onDismiss = { onShowCredits(false) })
    if (showSignal) SignalPathDialog(
        state.audioFormat,
        onDismiss = { onShowSignal(false) },
        song = current,
    )
}
