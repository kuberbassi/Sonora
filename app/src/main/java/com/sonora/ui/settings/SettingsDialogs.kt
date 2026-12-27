package com.sonora.ui.settings

import android.content.Context
import android.webkit.CookieManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.sonora.BuildConfig
import com.sonora.data.UpdateCheck
import com.sonora.data.account.AccountStore
import com.sonora.data.backup.BackupPreviewSummary
import com.sonora.data.backup.restoreAnySonoraBackup
import com.sonora.data.download.DownloadedPlayback
import com.sonora.data.download.downloadedPlayback
import com.sonora.data.download.withDownloadedPlayback
import com.sonora.data.history.History
import com.sonora.data.history.ListenedCollections
import com.sonora.data.history.ListeningHistoryTarget
import com.sonora.data.innertube.VideoQuality
import com.sonora.data.local.LocalMusic
import com.sonora.data.local.MusicFolder
import com.sonora.data.settings.AppSettings
import com.sonora.data.settings.ArtistShade
import com.sonora.data.settings.AudioQuality
import com.sonora.data.settings.AutomixPerformance
import com.sonora.data.settings.ChoiceMenuStyle
import com.sonora.data.settings.ControlStyle
import com.sonora.data.settings.CoverChange
import com.sonora.data.settings.DockLens
import com.sonora.data.settings.DockMotion
import com.sonora.data.settings.GlassStyle
import com.sonora.data.settings.InterfaceSettings
import com.sonora.data.settings.LibrarySettings
import com.sonora.data.settings.ListBackground
import com.sonora.data.settings.LyricsAnimation
import com.sonora.data.settings.PageButtons
import com.sonora.data.settings.PageLayout
import com.sonora.data.settings.PageTransition
import com.sonora.data.settings.PerformanceProfile
import com.sonora.data.settings.PlaybackSettings
import com.sonora.data.settings.PlayerStyle
import com.sonora.data.settings.Recommender
import com.sonora.data.settings.SheetStyle
import com.sonora.data.settings.performanceApplied
import com.sonora.i18n.Tr
import com.sonora.ui.ScreenCache
import com.sonora.ui.components.ChoiceSheet
import com.sonora.ui.components.FloatingDialog
import com.sonora.ui.components.GlassPerformance
import com.sonora.ui.components.SheetButton
import com.sonora.ui.components.SheetTone
import com.sonora.ui.components.WhatsNew
import com.sonora.ui.components.WhatsNewSheet
import com.sonora.ui.home.homeCacheKey
import com.sonora.ui.spotify.SpotifyConnection
import com.sonora.ui.theme.AppLanguage
import com.sonora.ui.theme.AppLanguages
import com.sonora.ui.theme.FontSettingsSheet
import com.sonora.ui.theme.Text
import com.sonora.ui.theme.tr
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement

@Stable
internal class SettingsDialogState {
    var downloadQualityDialog by mutableStateOf(false)
    var downloadedPlaybackDialog by mutableStateOf(false)
    var lyricsSourcesDialog by mutableStateOf(false)
    var lastFmDialog by mutableStateOf(false)
    var serverDialog by mutableStateOf(false)
    var listenBrainzDialog by mutableStateOf(false)
    var sponsorBlockDialog by mutableStateOf(false)
    var update by mutableStateOf<UpdateCheck.Release?>(null)
    var showWhatsNew by mutableStateOf(false)
    var playerStyleDialog by mutableStateOf(false)
    var automixPerformanceDialog by mutableStateOf(false)
    var profileDialog by mutableStateOf(false)
    var appIconDialog by mutableStateOf(false)
    var fontDialog by mutableStateOf(false)
    var languageDialog by mutableStateOf(false)
    var recommenderDialog by mutableStateOf(false)
    var historyTargetDialog by mutableStateOf(false)
    var followedDialog by mutableStateOf(false)
    var hiddenDialog by mutableStateOf(false)
    var lyricsAnimationDialog by mutableStateOf(false)
    var dockMotionDialog by mutableStateOf(false)
    var dockLensDialog by mutableStateOf(false)
    var glassStyleDialog by mutableStateOf(false)
    var sheetStyleDialog by mutableStateOf(false)
    var pageLayoutDialog by mutableStateOf(false)
    var choiceMenusDialog by mutableStateOf(false)
    var artistShadeDialog by mutableStateOf(false)
    var listBackgroundDialog by mutableStateOf(false)
    var pageButtonsDialog by mutableStateOf(false)
    var pageTransitionDialog by mutableStateOf(false)
    var coverChangeDialog by mutableStateOf(false)
    var controlStyleDialog by mutableStateOf(false)
    var confirmSignOut by mutableStateOf(false)
    var listenAsOpen by mutableStateOf(false)
    var qualityDialog by mutableStateOf<Boolean?>(null)
    var videoQualityDialog by mutableStateOf<Boolean?>(null)
    var audioAddons by mutableStateOf(false)
    var folderDialog by mutableStateOf(false)
    var confirmClearHistory by mutableStateOf(false)
    var pendingImport by mutableStateOf<Pair<JsonElement, BackupPreviewSummary>?>(null)
    var message by mutableStateOf<String?>(null)
}

@Composable
internal fun rememberSettingsDialogState(): SettingsDialogState = remember { SettingsDialogState() }

@Composable
internal fun SettingsDialogs(
    d: SettingsDialogState,
    context: Context,
    scope: CoroutineScope,
    ui: InterfaceSettings,
    pb: PlaybackSettings,
    lib: LibrarySettings,
    onSignIn: () -> Unit,
    pickMusicFolder: () -> Unit,
) {
    if (d.listenAsOpen) ListenAsSheet(
        onDismiss = { d.listenAsOpen = false },
        onAddAccount = { d.listenAsOpen = false; onSignIn() },
        onSignOutActive = { d.confirmSignOut = true },
    )
    if (d.audioAddons) AudioAddonsSheet { d.audioAddons = false }

    if (d.confirmClearHistory) {
        FloatingDialog(
            onDismissRequest = { d.confirmClearHistory = false },
            title = { Text("Clear listening history?") },
            text = { Text("This removes your Recents, Replay and Wrapped history on this device. Export a backup first if you may want it back.") },
            confirmButton = {
                SheetButton(
                    "Clear history",
                    onClick = {
                        d.confirmClearHistory = false
                        History.clear()
                        ListenedCollections.clear()
                        d.message = "Listening history cleared."
                    },
                )
            },
            dismissButton = {
                SheetButton("Cancel", onClick = { d.confirmClearHistory = false }, closes = true)
            },
        )
    }

    d.pendingImport?.let { (doc, summary) ->
        FloatingDialog(
            onDismissRequest = { d.pendingImport = null },
            title = { Text("Preview backup") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "${summary.source} backup v${summary.schemaVersion}" +
                            if (summary.checksumVerified) " · SHA-256 verified" else "",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        "${summary.playlistCount} playlists · ${summary.likedCount} liked songs · " +
                            "${summary.historyCount} plays · ${summary.wrappedMinutes} Wrapped min",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    if (summary.warnings.isNotEmpty()) {
                        Text(
                            summary.warnings.joinToString(" "),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            },
            confirmButton = {
                SheetButton(
                    "Import",
                    onClick = {
                        d.pendingImport = null
                        scope.launch {
                            d.message = runCatching {
                                withContext(Dispatchers.IO) {
                                    restoreAnySonoraBackup(doc)
                                }
                                "Imported ${summary.playlistCount} playlists, ${summary.likedCount} liked songs and ${summary.historyCount} plays."
                            }.getOrElse {
                                if (it.suppressed.isNotEmpty()) "Import failed and the previous data could not be fully restored."
                                else Tr.f("Import failed: {0}", it.message)
                            }
                        }
                    },
                )
            },
            dismissButton = {
                SheetButton("Cancel", onClick = { d.pendingImport = null }, closes = true)
            },
        )
    }

    d.videoQualityDialog?.let { wifi ->
        ChoiceSheet(
            title = if (wifi) "Video quality on Wi-Fi" else "Video quality on mobile data",
            options = VideoQuality.CHOICES,
            selected = if (wifi) pb.wifiVideoQuality else pb.mobileVideoQuality,
            label = { if (it == VideoQuality.AUTO) "Auto · follows the connection" else VideoQuality.label(it) },
            onSelect = { q -> AppSettings.updatePlayback { VideoQuality.withChoice(it, metered = !wifi, rung = q) } },
            onDismiss = { d.videoQualityDialog = null },
        )
    }
    d.qualityDialog?.let { wifi ->
        ChoiceSheet(
            title = if (wifi) "Quality on Wi-Fi" else "Quality on mobile data",
            options = AudioQuality.entries,
            selected = if (wifi) pb.wifiQuality else pb.mobileQuality,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { q -> AppSettings.updatePlayback { if (wifi) it.copy(wifiQuality = q) else it.copy(mobileQuality = q) } },
            onDismiss = { d.qualityDialog = null },
        )
    }
    if (d.lyricsSourcesDialog) LyricsSourcesDialog(onDismiss = { d.lyricsSourcesDialog = false })
    if (d.lastFmDialog) LastFmDialog(onDismiss = { d.lastFmDialog = false })
    if (d.serverDialog) ServerDialog(onDismiss = { d.serverDialog = false })
    if (d.listenBrainzDialog) ListenBrainzDialog(onDismiss = { d.listenBrainzDialog = false })
    if (d.sponsorBlockDialog) SponsorBlockDialog(onDismiss = { d.sponsorBlockDialog = false })
    d.update?.let { UpdateDialog(it, onDismiss = { d.update = null }) }
    if (d.showWhatsNew) WhatsNewSheet(
        WhatsNew.since(null, BuildConfig.VERSION_NAME, BuildConfig.CHANGELOG),
        BuildConfig.VERSION_NAME, onDismiss = { d.showWhatsNew = false },
    )
    if (d.followedDialog) FollowedArtistsDialog(onDismiss = { d.followedDialog = false })
    if (d.hiddenDialog) HiddenDialog(onDismiss = { d.hiddenDialog = false })
    if (d.appIconDialog) AppIconDialog { d.appIconDialog = false }
    if (d.fontDialog) FontSettingsSheet { d.fontDialog = false }
    if (d.profileDialog) {
        ChoiceSheet(
            title = "Performance profile",
            options = PerformanceProfile.entries,
            selected = ui.performanceProfile,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { profile ->
                val (newUi, newPb) = performanceApplied(AppSettings.ui.value, AppSettings.playback.value, profile)
                AppSettings.updateUi { newUi }
                AppSettings.updatePlayback { newPb }
                when (profile) {
                    PerformanceProfile.BATTERY_SAVER -> GlassPerformance.choose(true)
                    PerformanceProfile.PERFORMANCE -> GlassPerformance.choose(false)
                    else -> Unit
                }
            },
            onDismiss = { d.profileDialog = false },
        )
    }
    if (d.automixPerformanceDialog) {
        ChoiceSheet(
            title = "Automix performance",
            options = AutomixPerformance.entries,
            selected = pb.automixPerformance,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { v -> AppSettings.updatePlayback { it.copy(automixPerformance = v) } },
            onDismiss = { d.automixPerformanceDialog = false },
        )
    }
    if (d.playerStyleDialog) {
        ChoiceSheet(
            title = "Player layout",
            options = PlayerStyle.entries,
            selected = ui.playerStyle,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { v -> AppSettings.updateUi { it.copy(playerStyle = v, fullScreenCover = it.fullScreenCover || v == PlayerStyle.APPLE_MUSIC) } },
            onDismiss = { d.playerStyleDialog = false },
        )
    }
    if (d.languageDialog) {
        ChoiceSheet(
            title = tr("App language"),
            options = AppLanguage.entries,
            selected = AppLanguages.selected(context),
            label = { it.label },
            onSelect = { language -> d.languageDialog = false; AppLanguages.select(context, language) },
            onDismiss = { d.languageDialog = false },
        )
    }
    if (d.historyTargetDialog) {
        ChoiceSheet(
            title = "Sync listening history",
            options = ListeningHistoryTarget.entries,
            selected = pb.listeningHistoryTarget,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { target -> AppSettings.updatePlayback { it.copy(listeningHistoryTarget = target) } },
            onDismiss = { d.historyTargetDialog = false },
        )
    }
    if (d.recommenderDialog) {
        ChoiceSheet(
            title = "Recommendations",
            options = Recommender.entries,
            selected = pb.recommender,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { r ->
                com.sonora.data.MusicRepository.refreshHomeRecommendations()
                ScreenCache.invalidate(homeCacheKey(r))
                AppSettings.updatePlayback { it.copy(recommender = r) }
            },
            onDismiss = { d.recommenderDialog = false },
        )
    }
    if (d.controlStyleDialog && ui.playerStyle != PlayerStyle.APPLE_MUSIC) {
        ChoiceSheet(
            title = "Player buttons",
            options = ControlStyle.entries,
            selected = ui.controlStyle,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { c -> AppSettings.updateUi { it.copy(controlStyle = c) } },
            onDismiss = { d.controlStyleDialog = false },
        )
    }
    if (d.dockMotionDialog) {
        ChoiceSheet(
            title = "Dock animation",
            options = DockMotion.entries,
            selected = ui.dockMotion,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { m -> AppSettings.updateUi { it.copy(dockMotion = m) } },
            onDismiss = { d.dockMotionDialog = false },
        )
    }
    if (d.dockLensDialog) {
        ChoiceSheet(
            title = "Dock lens",
            options = DockLens.entries,
            selected = ui.dockLens,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { l -> AppSettings.updateUi { it.copy(dockLens = l) } },
            onDismiss = { d.dockLensDialog = false },
        )
    }
    if (d.artistShadeDialog) {
        ChoiceSheet(
            title = "Artist page shade",
            options = ArtistShade.entries,
            selected = ui.artistShade,
            label = { "${Tr.t(it.label)} · ${Tr.t(it.summary)}" },
            onSelect = { m -> AppSettings.updateUi { it.copy(artistShade = m) } },
            onDismiss = { d.artistShadeDialog = false },
        )
    }
    if (d.listBackgroundDialog) {
        ChoiceSheet(
            title = "Playlist page background",
            options = ListBackground.entries,
            selected = ui.listBackground,
            label = { "${Tr.t(it.label)} · ${Tr.t(it.summary)}" },
            onSelect = { m -> AppSettings.updateUi { it.copy(listBackground = m) } },
            onDismiss = { d.listBackgroundDialog = false },
        )
    }
    if (d.pageButtonsDialog) {
        ChoiceSheet(
            title = "Page buttons",
            options = PageButtons.entries,
            selected = ui.pageButtons,
            label = { "${Tr.t(it.label)} · ${Tr.t(it.summary)}" },
            onSelect = { b -> AppSettings.updateUi { it.copy(pageButtons = b) } },
            onDismiss = { d.pageButtonsDialog = false },
        )
    }
    if (d.choiceMenusDialog) {
        ChoiceSheet(
            title = "Choice menus",
            options = ChoiceMenuStyle.entries,
            selected = ui.choiceMenus,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { m -> AppSettings.updateUi { it.copy(choiceMenus = m) } },
            onDismiss = { d.choiceMenusDialog = false },
        )
    }
    if (d.pageLayoutDialog) {
        ChoiceSheet(
            title = "Page layout",
            options = PageLayout.entries,
            selected = ui.pageLayout,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { l -> AppSettings.updateUi { it.copy(pageLayout = l) } },
            onDismiss = { d.pageLayoutDialog = false },
        )
    }
    if (d.sheetStyleDialog) {
        ChoiceSheet(
            title = "Sheet style",
            options = SheetStyle.entries,
            selected = ui.sheetStyle,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { s -> AppSettings.updateUi { it.copy(sheetStyle = s) } },
            onDismiss = { d.sheetStyleDialog = false },
        )
    }
    if (d.glassStyleDialog) {
        ChoiceSheet(
            title = "Glass style",
            options = GlassStyle.entries,
            selected = ui.glassStyle,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { g -> AppSettings.updateUi { it.copy(glassStyle = g) } },
            onDismiss = { d.glassStyleDialog = false },
        )
    }
    if (d.pageTransitionDialog) {
        ChoiceSheet(
            title = "Page transitions",
            options = PageTransition.entries,
            selected = ui.pageTransition,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { t -> AppSettings.updateUi { it.copy(pageTransition = t) } },
            onDismiss = { d.pageTransitionDialog = false },
        )
    }
    if (d.coverChangeDialog) {
        ChoiceSheet(
            title = "Song change",
            options = CoverChange.entries,
            selected = ui.coverChange,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { c -> AppSettings.updateUi { it.copy(coverChange = c) } },
            onDismiss = { d.coverChangeDialog = false },
        )
    }
    if (d.lyricsAnimationDialog) {
        ChoiceSheet(
            title = "Lyrics animation",
            options = LyricsAnimation.entries,
            selected = ui.lyricsAnimation,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { a -> AppSettings.updateUi { it.copy(lyricsAnimation = a) } },
            onDismiss = { d.lyricsAnimationDialog = false },
        )
    }
    if (d.downloadQualityDialog) {
        ChoiceSheet(
            title = "Download quality",
            options = AudioQuality.entries.filterNot { it == AudioQuality.AUTO },
            selected = lib.downloadQuality,
            label = { "${it.label} · ${if (it == AudioQuality.MAX) "Lossless from add-ons when available; YouTube fallback" else it.summary}" },
            onSelect = { q -> AppSettings.updateLibrary { it.copy(downloadQuality = q) } },
            onDismiss = { d.downloadQualityDialog = false },
        )
    }
    if (d.downloadedPlaybackDialog) {
        val currentPb by AppSettings.playback.collectAsState()
        ChoiceSheet(
            title = "Stream downloaded songs",
            options = DownloadedPlayback.entries,
            selected = currentPb.downloadedPlayback,
            label = { "${it.label} · ${it.summary}" },
            onSelect = { c -> AppSettings.updatePlayback { it.withDownloadedPlayback(c) } },
            onDismiss = { d.downloadedPlaybackDialog = false },
        )
    }
    if (d.confirmSignOut) {
        FloatingDialog(
            onDismissRequest = { d.confirmSignOut = false },
            title = { Text("Sign out?") },
            text = { Text("Your likes and playlists on this device stay. YouTube Music stops seeing what you play here.") },
            confirmButton = {
                SheetButton("Sign out", tone = SheetTone.Danger, onClick = {
                    d.confirmSignOut = false
                    AccountStore.signOut()
                    SpotifyConnection.keepingSpotify { CookieManager.getInstance().removeAllCookies(it) }
                })
            },
            dismissButton = { SheetButton("Cancel", onClick = { d.confirmSignOut = false }, closes = true) },
        )
    }
    if (d.folderDialog) {
        var folders by remember { mutableStateOf<List<Pair<String, Int>>>(emptyList()) }
        LaunchedEffect(Unit) { folders = runCatching { LocalMusic.folders(context) }.getOrDefault(emptyList()) }
        val pickedRow = "//picked"
        val pickRow = "//pick"
        ChoiceSheet(
            title = "Local music folder",
            options = listOf<String?>(null) + folders.map { it.first } + listOfNotNull(lib.localTree?.let { pickedRow }) + pickRow,
            selected = if (lib.localTree != null) pickedRow else lib.localFolder,
            label = { f ->
                when (f) {
                    null -> "All audio folders · Every song on the phone"
                    pickRow -> "Choose a folder… · Sonora reads only that folder and its subfolders"
                    pickedRow -> Tr.f("{0} · The folder you picked", lib.localTreeName ?: Tr.t("Picked folder"))
                    else -> {
                        val n = folders.firstOrNull { it.first == f }?.second ?: 0
                        "$f · $n ${if (n == 1) "song" else "songs"}"
                    }
                }
            },
            onSelect = { f ->
                when (f) {
                    pickRow -> pickMusicFolder()
                    pickedRow -> Unit
                    else -> {
                        if (lib.localTree != null) MusicFolder.forget(context)
                        AppSettings.updateLibrary { it.copy(localFolder = f) }
                    }
                }
            },
            onDismiss = { d.folderDialog = false },
        )
    }
    d.message?.let { m ->
        FloatingDialog(onDismissRequest = { d.message = null }, confirmButton = { SheetButton("OK", onClick = { d.message = null }, closes = true) }, text = { Text(m) })
    }
}
