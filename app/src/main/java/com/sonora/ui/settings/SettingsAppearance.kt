package com.sonora.ui.settings

import android.content.Context
import android.os.Build
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.sonora.data.settings.AppSettings
import com.sonora.data.settings.InterfaceSettings
import com.sonora.data.settings.PageLayout
import com.sonora.data.settings.PaletteStyleOption
import com.sonora.data.settings.PlayerBackground
import com.sonora.data.settings.PlayerStyle
import com.sonora.data.settings.SEED_COLORS
import com.sonora.data.settings.ThemeMode
import com.sonora.data.settings.ThemeSettings
import com.sonora.ui.components.AppSwitch
import com.sonora.ui.components.NavRow
import com.sonora.ui.components.PillSegmented
import com.sonora.ui.components.RowDivider
import com.sonora.ui.components.SettingRow
import com.sonora.ui.components.ToggleRow
import com.sonora.ui.components.liquidGlassSupported
import com.sonora.ui.theme.AppIcons
import com.sonora.ui.theme.AppShapes
import com.sonora.ui.theme.Icon
import com.sonora.ui.theme.Text
import kotlin.math.roundToInt

@OptIn(ExperimentalLayoutApi::class)
internal fun appearanceSection(
    d: SettingsDialogState,
    context: Context,
    theme: ThemeSettings,
    ui: InterfaceSettings,
    poster: Boolean,
    reduced: Boolean,
    appleStyle: Boolean,
    amoledPlayer: Boolean,
    railShown: Boolean,
    spotifyConnected: Boolean,
): Section =
        Section(
            "Appearance",
            listOfNotNull(
                Entry("Theme", "dark light system") {
                    SettingRow("Theme", icon = ImageVector.vectorResource(AppIcons.Palette), below = {
                        PillSegmented(ThemeMode.entries, theme.mode, { it.label }, { m -> AppSettings.updateTheme { it.copy(mode = m) } })
                    })
                },
                Entry("Color from artwork", "tint album cover") {
                    ToggleRow("Color from artwork", theme.colorFromArtwork, { v -> AppSettings.updateTheme { it.copy(colorFromArtwork = v) } }, summary = "Tint the app with the playing song's cover", icon = ImageVector.vectorResource(AppIcons.AutoAwesome))
                },
                Entry("Mini player takes the cover's colour", "mini player pill tint colour artwork plain") {
                    ToggleRow("Mini player takes the cover's colour", ui.miniPlayerTint, { v -> AppSettings.updateUi { it.copy(miniPlayerTint = v) } }, summary = "Off keeps the small player's glass plain, whatever is playing", icon = ImageVector.vectorResource(AppIcons.AutoAwesome))
                },
                Entry("Artist pages take the photo's colour", "artist page tint colour photo background") {
                    ToggleRow("Artist pages take the photo's colour", ui.artistPageTint, { v -> AppSettings.updateUi { it.copy(artistPageTint = v) } }, summary = "Off keeps artist pages in the app's own colours", icon = ImageVector.vectorResource(AppIcons.AutoAwesome))
                },
                Entry("Artist page shade", "artist page tint light dark deep soft shade colour photo background") {
                    // The shade is of the photo's colour, so with that off there's nothing to shade.
                    NavRow("Artist page shade", { d.artistShadeDialog = true }, summary = ui.artistShade.summary,
                        icon = ImageVector.vectorResource(AppIcons.AutoAwesome), value = ui.artistShade.label,
                        enabled = ui.artistPageTint, disabledReason = "Only when Artist pages take the photo's colour is on")
                },
                Entry("Playlist page background", "playlist album liked spotify page background cover colour accent blur fade plain dark light") {
                    NavRow("Playlist page background", { d.listBackgroundDialog = true }, summary = ui.listBackground.summary, icon = ImageVector.vectorResource(AppIcons.AutoAwesome), value = ui.listBackground.label)
                },
                Entry("Material You", "wallpaper dynamic color") {
                    val supported = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
                    ToggleRow(
                        "Material You",
                        theme.dynamicColor,
                        { v -> AppSettings.updateTheme { it.copy(dynamicColor = v) } },
                        summary = if (supported) "Use your wallpaper's colors when nothing is playing" else "Needs Android 12",
                        icon = ImageVector.vectorResource(AppIcons.Wallpaper),
                        enabled = supported,
                    )
                },
                Entry("Accent color", "color") {
                    SettingRow("Accent color", icon = ImageVector.vectorResource(AppIcons.Palette), below = {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            SEED_COLORS.forEach { argb ->
                                val selected = theme.seedColor == argb
                                Box(
                                    Modifier.size(38.dp).clip(CircleShape).background(Color(argb))
                                        .border(if (selected) 3.dp else 0.dp, MaterialTheme.colorScheme.onSurface, CircleShape)
                                        .clickable { AppSettings.updateTheme { it.copy(seedColor = argb) } },
                                    contentAlignment = Alignment.Center,
                                ) { if (selected) Icon(ImageVector.vectorResource(AppIcons.Check), null, tint = Color.White, modifier = Modifier.size(20.dp)) }
                            }
                        }
                    })
                },
                Entry("Palette style", "colour scheme tonal vibrant expressive fidelity fruit salad neutral monochrome grey") {
                    // The style shapes the scheme made from the accent or a song's cover (SonoraTheme);
                    // Material You's wallpaper scheme is the system's own, so with it on and the cover
                    // not followed, the style has nothing to shape.
                    val wallpaperOnly = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && theme.dynamicColor && !theme.colorFromArtwork
                    SettingRow(
                        "Palette style",
                        summary = theme.paletteStyle.summary,
                        icon = ImageVector.vectorResource(AppIcons.Palette),
                        enabled = !wallpaperOnly,
                        disabledReason = "Material You uses your wallpaper's own palette. Turn on Color from artwork to style a song's colours",
                        below = {
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                PaletteStyleOption.entries.forEach { s ->
                                    FilterChip(theme.paletteStyle == s, { AppSettings.updateTheme { it.copy(paletteStyle = s) } }, label = { Text(com.sonora.ui.theme.tr(s.label)) })
                                }
                            }
                        },
                    )
                },
                Entry("App language", "language locale hindi punjabi english भाषा ਭਾਸ਼ਾ") {
                    NavRow("App language", { d.languageDialog = true }, icon = ImageVector.vectorResource(AppIcons.Language),
                        value = com.sonora.ui.theme.AppLanguages.selected(context).label)
                },
                Entry("App icon", "launcher icon design glass pearl midnight rose sunset ocean aurora gold neon") {
                    NavRow("App icon", { d.appIconDialog = true }, summary = "Choose the Sonora icon on your home screen", icon = ImageVector.vectorResource(AppIcons.Palette))
                },
                Entry("Fonts & readability", "font typeface text weight bold thin ttf otf import custom") {
                    NavRow("Fonts & readability", { d.fontDialog = true }, summary = "Built-in fonts, text weight and your own font file", icon = ImageVector.vectorResource(AppIcons.TextFields), value = theme.font.label)
                },
                Entry("Material look", "material you material design expressive m3 flat google pixel android 16 rounded colourful colorful no glass no blur performance slow phone low end battery simple") {
                    ToggleRow(
                        "Material look",
                        ui.materialLook,
                        { v -> AppSettings.updateAll { com.sonora.data.settings.materialLookApplied(it, v) } },
                        summary = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                            "Material 3 Expressive: rounder shapes, springy motion and solid surfaces in your wallpaper's colours, with no glass or blur. Turning it off brings back your look"
                        } else {
                            "Material 3 Expressive: rounder shapes, springy motion and solid, colourful surfaces, with no glass or blur. Turning it off brings back your look"
                        },
                        icon = ImageVector.vectorResource(AppIcons.Palette),
                    )
                },
                Entry("Pure black", "oled amoled") {
                    ToggleRow("Pure black", theme.pureBlack, { v -> AppSettings.updateTheme { it.copy(pureBlack = v) } }, summary = "Black backgrounds with neutral gray cards in dark theme", icon = ImageVector.vectorResource(AppIcons.Wallpaper))
                },
                Entry("Player layout", "player style layout vinyl record lyrics minimal classic screen") {
                    NavRow("Player layout", { d.playerStyleDialog = true }, summary = ui.playerStyle.summary, icon = ImageVector.vectorResource(AppIcons.Album), value = ui.playerStyle.label)
                },
                Entry("Player beside the page", "tablet foldable large screen side pane docked player split landscape") {
                    ToggleRow(
                        "Player beside the page",
                        ui.sidePlayer,
                        { v -> AppSettings.updateUi { it.copy(sidePlayer = v) } },
                        summary = "On large screens, the player stays open on the right while music plays",
                        icon = ImageVector.vectorResource(AppIcons.VerticalSplit),
                        enabled = ui.wideLayout,
                        disabledReason = "Only with Wide-screen layout on",
                    )
                },
                Entry("Player buttons", "play pause next previous skip controls buttons design morph disc squircle glass") {
                    // The Apple Music inspired player always draws its own buttons, so the design
                    // chosen here does nothing there: shown dimmed, and kept for the other layouts.
                    NavRow(
                        "Player buttons", { d.controlStyleDialog = true },
                        summary = ui.controlStyle.summary,
                        icon = ImageVector.vectorResource(AppIcons.PlayCircle), value = ui.controlStyle.label, enabled = !appleStyle,
                        disabledReason = "Not with the Apple Music inspired player, which has buttons of its own",
                    )
                },
                Entry("Dock animation", "navigation bar dock fold hide scroll animation motion squash pop") {
                    // The side rail has no dock to fold.
                    NavRow("Dock animation", { d.dockMotionDialog = true }, summary = ui.dockMotion.summary, icon = ImageVector.vectorResource(AppIcons.Dock), value = ui.dockMotion.label,
                        enabled = !railShown,
                        disabledReason = "Not with the side rail this wide window uses")
                },
                Entry("Dock lens", "navigation bar dock tab highlight selection pill indicator jelly stretch glide jump hop poster") {
                    // Reduced motion always glides.
                    NavRow("Dock lens", { d.dockLensDialog = true },
                        summary = ui.dockLens.summary,
                        icon = ImageVector.vectorResource(AppIcons.Lens), value = ui.dockLens.label,
                        enabled = !reduced,
                        disabledReason = "Glides while Reduce animation is on")
                },
                Entry("Dock slides away", "dock slides away hide navigation bar bottom pages liked playlist artist settings mini player") {
                    ToggleRow("Dock slides away", ui.dockSlidesAway, { v -> AppSettings.updateUi { it.copy(dockSlidesAway = v) } }, summary = "Gives the mini player the whole bottom bar", icon = ImageVector.vectorResource(AppIcons.Dock),
                        enabled = !railShown, disabledReason = "Not with the side rail this wide window uses")
                },
                Entry("Opening animation", "splash start launch intro logo reveal dive") {
                    ToggleRow(
                        "Opening animation",
                        ui.openingAnimation,
                        { v -> AppSettings.updateUi { it.copy(openingAnimation = v) } },
                        summary = "Plays the logo dive when the app starts",
                        icon = ImageVector.vectorResource(AppIcons.AutoAwesome),
                        enabled = !reduced,
                        disabledReason = "Off while Reduce animation is on",
                    )
                },
                Entry("Liquid song start", "liquid glass song start play tap cover flip disc drop droplet bubble mini player animation") {
                    ToggleRow(
                        "Liquid song start",
                        ui.liquidSongStart,
                        { v -> AppSettings.updateUi { it.copy(liquidSongStart = v) } },
                        summary = "A tapped song's cover flips into a disc, drops into the mini player and fills the player through a drop of glass",
                        icon = ImageVector.vectorResource(AppIcons.AutoAwesome),
                        enabled = !reduced,
                        disabledReason = "Off while Reduce animation is on",
                    )
                },
                Entry("Page transitions", "navigation animation screen open back slide fade zoom rise") {
                    // Reduced motion is a short cross-fade whatever the choice (PageMotion).
                    NavRow("Page transitions", { d.pageTransitionDialog = true }, summary = ui.pageTransition.summary, icon = ImageVector.vectorResource(AppIcons.SwapHoriz), value = ui.pageTransition.label,
                        enabled = !reduced, disabledReason = "A short fade while Reduce animation is on")
                },
                Entry("Double-tap to skip 10 seconds", "double tap cover seek forward back rewind ten seconds gesture") {
                    ToggleRow("Double-tap to skip 10 seconds", ui.doubleTapSeek, { v -> AppSettings.updateUi { it.copy(doubleTapSeek = v) } }, summary = "Double-tap the cover's sides to skip 10 seconds", icon = ImageVector.vectorResource(AppIcons.TouchApp))
                },
                Entry("Glow under the cover", "glow shadow light cover colour bass pulse") {
                    // The glow is drawn only under the Classic and Minimal players' square cover
                    // (ArtworkPane), never under a full-screen one, and not over AMOLED black.
                    val glowWhyNot = when {
                        appleStyle -> "Not with the Apple Music inspired player"
                        ui.playerStyle != PlayerStyle.CLASSIC && ui.playerStyle != PlayerStyle.MINIMAL -> "Only with the Classic and Minimal players"
                        amoledPlayer -> "Not with the AMOLED black player background"
                        reduced -> "Off while Reduce animation is on"
                        ui.fullScreenCover -> "Not with Full-screen cover art"
                        poster -> "Only with the Classic page layout. The Poster player's cover is always full-screen"
                        else -> null
                    }
                    // Greyed with what it's set to showing, which comes back with the cover that draws it.
                    ToggleRow("Glow under the cover", ui.coverGlow, { v -> AppSettings.updateUi { it.copy(coverGlow = v) } },
                        summary = "A soft glow under the cover that moves with the bass",
                        icon = ImageVector.vectorResource(AppIcons.AutoAwesome), enabled = glowWhyNot == null, disabledReason = glowWhyNot)
                },
                Entry("Song change", "cover change next song skip animation flip carousel deck fade") {
                    NavRow("Song change", { d.coverChangeDialog = true }, summary = ui.coverChange.summary, icon = ImageVector.vectorResource(AppIcons.SwapHoriz), value = ui.coverChange.label,
                        enabled = !reduced, disabledReason = "Always a fade while Reduce animation is on")
                },
                Entry("Player background", "cover blur blurred mesh gradient echo glow colours pure black oled amoled") {
                    SettingRow("Player background", icon = ImageVector.vectorResource(AppIcons.Wallpaper), below = {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            PlayerBackground.entries.forEach { b ->
                                FilterChip(theme.playerBackground == b, { AppSettings.updateTheme { it.copy(playerBackground = b) } }, label = { Text(b.label) })
                            }
                        }
                    })
                },
                Entry("Moving cover art", "motion artwork canvas animated cover drift zoom") {
                    ToggleRow("Moving cover art", ui.movingCover, { v -> AppSettings.updateUi { it.copy(movingCover = v) } }, summary = "Slowly drifts and zooms the cover in the player", icon = ImageVector.vectorResource(AppIcons.Animation),
                        enabled = !reduced, disabledReason = "Off while Reduce animation is on")
                },
                Entry("Moving covers on Home", "motion artwork animated cover drift zoom home cards mixes") {
                    ToggleRow("Moving covers on Home", ui.homeMovingCovers, { v -> AppSettings.updateUi { it.copy(homeMovingCovers = v) } }, summary = "Slowly drifts and zooms covers on Home", icon = ImageVector.vectorResource(AppIcons.Animation),
                        enabled = !reduced, disabledReason = "Off while Reduce animation is on")
                },
                Entry("Page layout", "layout poster classic album playlist artist page design look header") {
                    NavRow("Page layout", { d.pageLayoutDialog = true }, summary = ui.pageLayout.summary, icon = ImageVector.vectorResource(AppIcons.GridView), value = ui.pageLayout.label)
                },
                Entry("Page buttons", "play shuffle save follow header buttons glass liquid frosted accent colour color solid fill album playlist liked artist page") {
                    NavRow("Page buttons", { d.pageButtonsDialog = true }, summary = ui.pageButtons.summary, icon = ImageVector.vectorResource(AppIcons.AutoAwesome), value = ui.pageButtons.label)
                },
                Entry("Full-screen playlist covers", "playlist album cover art edge full screen header") {
                    // Poster pages always open with their cover edge to edge (fullListCover), so the switch is the Classic layout's.
                    ToggleRow("Full-screen playlist covers", ui.fullScreenListCover, { v -> AppSettings.updateUi { it.copy(fullScreenListCover = v) } }, summary = "Opens playlists and albums with a full-width cover", icon = ImageVector.vectorResource(AppIcons.Fullscreen),
                        enabled = !poster, disabledReason = "Only with the Classic page layout. Poster pages always open edge to edge")
                },
                Entry("Liked Music cover", "liked music cover heart newest latest song artwork") {
                    ToggleRow("Liked Music cover", ui.likedCoverFromLatest, { v -> AppSettings.updateUi { it.copy(likedCoverFromLatest = v) } }, summary = "Uses your newest liked song as the Liked cover", icon = ImageVector.vectorResource(AppIcons.Favorite))
                },
                Entry("Full-screen cover art", "artwork edge") {
                    // The Poster layout always gives the player its cover edge to edge, whatever this says (PlayerScreen).
                    ToggleRow("Full-screen cover art", ui.fullScreenCover, { v -> AppSettings.updateUi { it.copy(fullScreenCover = v) } }, summary = "Stretches the cover to the player's edges", icon = ImageVector.vectorResource(AppIcons.Fullscreen),
                        enabled = !poster, disabledReason = "Only with the Classic page layout. The Poster player's cover is always full-screen")
                },
                Entry("Cover corners", "artwork corner radius round square sharp shape thumbnail") {
                    val cornersWhyNot = when {
                        ui.playerStyle in listOf(PlayerStyle.VINYL, PlayerStyle.CASSETTE, PlayerStyle.HALO, PlayerStyle.POLAROID) ->
                            com.sonora.i18n.Tr.f("Not with the {0} player, which draws its own cover", com.sonora.ui.theme.tr(ui.playerStyle.label))
                        !com.sonora.ui.components.playerCoverEdgeToEdge(ui, theme) -> null
                        ui.fullScreenCover -> "Turn off Full-screen cover art to shape the cover"
                        else -> "Only with the Classic page layout. The Poster player's cover is always full-screen"
                    }
                    SettingRow(
                        "Cover corners",
                        summary = when {
                            ui.coverCornerDp == 0 -> "Square, with sharp corners"
                            else -> com.sonora.i18n.Tr.f("Rounded by {0} dp", ui.coverCornerDp)
                        },
                        icon = ImageVector.vectorResource(AppIcons.RoundedCorner),
                        // Only the plain square cover is shaped (ArtworkPane): not an edge-to-edge one,
                        // which the Poster layout always gives those players, nor the record, tape,
                        // halo or instant photo the other players draw.
                        enabled = cornersWhyNot == null,
                        disabledReason = cornersWhyNot,
                        below = {
                            Slider(
                                value = ui.coverCornerDp.toFloat(),
                                onValueChange = { v -> AppSettings.updateUi { it.copy(coverCornerDp = (v / 4).roundToInt() * 4) } },
                                valueRange = 0f..40f,
                                steps = 9,
                            )
                        },
                    )
                },
                Entry("Match background to cover", "background colour seamless") {
                    // Only a full-screen cover is matched (PlayerBackdrop), and only the plain-cover players have one.
                    val matchWhyNot = when {
                        !appleStyle && ui.playerStyle != PlayerStyle.CLASSIC && ui.playerStyle != PlayerStyle.MINIMAL -> "Only with the Apple Music inspired, Classic and Minimal players"
                        amoledPlayer -> "Not with the AMOLED black player background"
                        !ui.fullScreenCover && !poster -> "Only with Full-screen cover art on"
                        else -> null
                    }
                    ToggleRow("Match background to cover", ui.coverColorBackground, { v -> AppSettings.updateUi { it.copy(coverColorBackground = v) } }, summary = "Tints the player's background with the cover's colour", icon = ImageVector.vectorResource(AppIcons.Palette),
                        enabled = matchWhyNot == null, disabledReason = matchWhyNot)
                },
                Entry("Wavy seek bar", "wave progress slider") {
                    // The Apple Music inspired player keeps its bar plain, and reduced motion keeps every bar still.
                    ToggleRow("Wavy seek bar", ui.wavySeekbar, { v -> AppSettings.updateUi { it.copy(wavySeekbar = v) } },
                        summary = "The played part of the bar ripples while music plays",
                        icon = ImageVector.vectorResource(AppIcons.Waves), enabled = !appleStyle && !reduced,
                        disabledReason = if (appleStyle) "Not with the Apple Music inspired player, whose bar stays plain" else "Off while Reduce animation is on")
                },
                Entry("Seek bar waveform", "song wave shape above progress bar audio peaks") {
                    // The plain bar only: the wavy bar draws its own wave, and the Apple Music
                    // inspired player keeps its bar plain. Read from the audio already on the
                    // phone, so a song shows its wave once it has played or downloaded.
                    ToggleRow("Seek bar waveform", ui.seekbarWaveform, { v -> AppSettings.updateUi { it.copy(seekbarWaveform = v) } },
                        summary = "Waves above the bar that dance with the beat",
                        icon = ImageVector.vectorResource(AppIcons.Equalizer), enabled = !appleStyle && !ui.wavySeekbar,
                        disabledReason = if (appleStyle) "Not with the Apple Music inspired player, whose bar stays plain" else "Not with the wavy seek bar, which draws its own wave", beta = true)
                },
                Entry("Lyric preview while seeking", "scrub seek bar lyric line preview bubble drag") {
                    ToggleRow("Lyric preview while seeking", ui.lyricScrubPreview, { v -> AppSettings.updateUi { it.copy(lyricScrubPreview = v) } }, summary = "Shows the lyric at that point while you drag the seek bar", icon = ImageVector.vectorResource(AppIcons.Lyrics))
                },
                Entry("Seek bar thickness", "progress bar seek slider thin thick height") {
                    SettingRow("Seek bar thickness", icon = ImageVector.vectorResource(AppIcons.LineWeight), below = {
                        PillSegmented(com.sonora.data.settings.SeekbarThickness.entries, ui.seekbarThickness, { it.label }, { v -> AppSettings.updateUi { it.copy(seekbarThickness = v) } })
                    })
                },
                Entry("Seek bar handle", "progress bar thumb knob dot line handle") {
                    SettingRow("Seek bar handle", icon = ImageVector.vectorResource(AppIcons.RadioButtonChecked), below = {
                        PillSegmented(com.sonora.data.settings.SeekbarThumb.entries, ui.seekbarThumb, { it.label }, { v -> AppSettings.updateUi { it.copy(seekbarThumb = v) } })
                    })
                },
                Entry("Seek bar colour", "progress bar color accent gradient") {
                    SettingRow("Seek bar colour", summary = "Accent and Gradient follow the cover's colours", icon = ImageVector.vectorResource(AppIcons.Palette), below = {
                        PillSegmented(com.sonora.data.settings.SeekbarColor.entries, ui.seekbarColor, { it.label }, { v -> AppSettings.updateUi { it.copy(seekbarColor = v) } })
                    })
                },
                Entry("Seek bar time", "progress bar remaining total length duration time left") {
                    SettingRow("Time on the right", icon = ImageVector.vectorResource(AppIcons.Schedule), below = {
                        PillSegmented(com.sonora.data.settings.SeekbarTime.entries, ui.seekbarTime, { it.label }, { v -> AppSettings.updateUi { it.copy(seekbarTime = v) } })
                    })
                },
                Entry("Audio details page", "signal path pipeline format details bit perfect output routing codec resolution") {
                    SettingRow("Audio details page", summary = "Choose what tapping the quality label opens", icon = ImageVector.vectorResource(AppIcons.GraphicEq), below = {
                        PillSegmented(com.sonora.data.settings.SignalPathStyle.entries, ui.signalPathStyle, { it.label }, { v -> AppSettings.updateUi { it.copy(signalPathStyle = v) } })
                    })
                },
                Entry("Song part marks", "seek bar chorus verse dots marks parts") {
                    ToggleRow("Song part marks", ui.seekbarMarks, { v -> AppSettings.updateUi { it.copy(seekbarMarks = v) } }, summary = "Marks verses and choruses with dots on the seek bar", icon = ImageVector.vectorResource(AppIcons.MoreHoriz))
                },
                Entry("Skip to chorus", "chorus jump skip button song parts") {
                    ToggleRow("Skip to chorus button", ui.skipToChorus, { v -> AppSettings.updateUi { it.copy(skipToChorus = v) } }, summary = "Adds a button that jumps to the next chorus", icon = ImageVector.vectorResource(AppIcons.FastForward))
                },
                Entry("Audio quality label", "audio source quality pill badge codec bitrate jiosaavn youtube") {
                    ToggleRow("Show the quality label", ui.sourcePill, { v -> AppSettings.updateUi { it.copy(sourcePill = v) } }, summary = "Shows quality below the seek bar; tap for the signal path", icon = ImageVector.vectorResource(AppIcons.HighQuality))
                },
                Entry("Like button colour", "like heart star favourite favorite cover colour color player") {
                    ToggleRow("Like button colour", ui.likeCoverColor, { v -> AppSettings.updateUi { it.copy(likeCoverColor = v) } }, summary = "The filled heart and star take the playing cover's colour", icon = ImageVector.vectorResource(AppIcons.Favorite))
                },
                Entry("Album covers", "artwork cover musicbrainz cover art archive video thumbnail") {
                    ToggleRow("Sharper album covers", ui.albumCovers, { v -> AppSettings.updateUi { it.copy(albumCovers = v) } }, summary = "Shows sharper album covers from Apple Music, Deezer and more", icon = ImageVector.vectorResource(AppIcons.Album))
                },
                Entry("Artist signatures", "artist signature handwritten autograph name artist page header") {
                    com.sonora.ui.browse.ArtistSignatureSettings()
                },
                Entry("Animated covers", "apple music motion artwork video moving album cover animated") {
                    // With motion reduced no clip is fetched or played (PlayerViewModel), so these do nothing then.
                    ToggleRow("Animated covers", ui.animatedCovers, { v -> AppSettings.updateUi { it.copy(animatedCovers = v) } }, summary = "Loops Apple Music's moving covers in the player", icon = ImageVector.vectorResource(AppIcons.Animation),
                        enabled = !reduced, disabledReason = "Off while Reduce animation is on")
                    if (ui.animatedCovers) {
                        RowDivider()
                        SettingRow("Animated cover quality", summary = when (ui.motionQuality) {
                            com.sonora.data.settings.MotionQuality.LOW -> "Up to 768 px, about 1.5 Mbps. Lightest on data"
                            com.sonora.data.settings.MotionQuality.MEDIUM -> "Up to 1080 px, about 4 Mbps"
                            com.sonora.data.settings.MotionQuality.HIGH -> "Up to 2160 px square, about 15 Mbps. Sharpest, uses the most data"
                        }, icon = ImageVector.vectorResource(AppIcons.HighQuality), enabled = !reduced, disabledReason = "Off while Reduce animation is on", below = {
                            PillSegmented(com.sonora.data.settings.MotionQuality.entries, ui.motionQuality, { it.label }, { v -> AppSettings.updateUi { it.copy(motionQuality = v) } })
                        })
                    }
                },
                // Shown once Spotify is connected; before that the Spotify row above says what it adds.
                if (spotifyConnected) Entry("Spotify", "spotify canvas video loop background likes mixes home") {
                    ToggleRow("Spotify Canvas", ui.spotifyCanvas, { v -> AppSettings.updateUi { it.copy(spotifyCanvas = v) } }, summary = "Loops the song's Spotify Canvas behind the player", icon = ImageVector.vectorResource(AppIcons.Animation),
                        enabled = !reduced, disabledReason = "Off while Reduce animation is on")
                    RowDivider()
                    // How a Canvas is shaded, so only while one can play.
                    SettingRow("Behind the title and controls", summary = ui.canvasLook.summary, icon = ImageVector.vectorResource(AppIcons.BlurOn),
                        enabled = ui.spotifyCanvas && !reduced, disabledReason = if (reduced) "Off while Reduce animation is on" else "Only with Spotify Canvas on", below = {
                            PillSegmented(com.sonora.data.settings.CanvasLook.entries, ui.canvasLook, { it.label }, { v -> AppSettings.updateUi { it.copy(canvasLook = v) } })
                        })
                    RowDivider()
                    ToggleRow("Canvas takes the screen", ui.canvasFocus, { v -> AppSettings.updateUi { it.copy(canvasFocus = v) } }, summary = "While a Canvas plays, the controls slide down after a few seconds, leaving the title. Swipe up or tap to bring them back.", icon = ImageVector.vectorResource(AppIcons.Animation),
                        enabled = ui.spotifyCanvas && !reduced, disabledReason = if (reduced) "Off while Reduce animation is on" else "Only with Spotify Canvas on")
                    RowDivider()
                    ToggleRow("Lyrics line stays", ui.canvasLyricsLine, { v -> AppSettings.updateUi { it.copy(canvasLyricsLine = v) } }, summary = "While a Canvas takes the screen, the current lyrics line stays under the title instead of sliding away with the controls.", icon = ImageVector.vectorResource(AppIcons.Lyrics),
                        enabled = ui.spotifyCanvas && ui.canvasFocus && !reduced, disabledReason = if (reduced) "Off while Reduce animation is on" else if (!ui.spotifyCanvas) "Only with Spotify Canvas on" else "Only with Canvas takes the screen on")
                    RowDivider()
                    ToggleRow("Save likes to Spotify", ui.spotifySaveLikes, { v -> AppSettings.updateUi { it.copy(spotifySaveLikes = v) } }, summary = "Saves your likes to Spotify, without adding plays", icon = ImageVector.vectorResource(AppIcons.Favorite))
                    RowDivider()
                    ToggleRow("Spotify mixes on Home", ui.spotifyMixes, { v -> AppSettings.updateUi { it.copy(spotifyMixes = v) } }, summary = "Your Spotify mixes and playlists, played from YouTube Music", icon = ImageVector.vectorResource(AppIcons.Album))
                } else null,
                Entry("Animated covers on Wi-Fi only", "mobile data metered save data wifi animated covers canvas video") {
                    ToggleRow("Animated covers on Wi-Fi only", ui.animatedCoversWifiOnly, { v -> AppSettings.updateUi { it.copy(animatedCoversWifiOnly = v) } }, summary = "Animated covers and Canvas don't load on mobile data", icon = ImageVector.vectorResource(AppIcons.Wifi),
                        enabled = !reduced && (ui.animatedCovers || (spotifyConnected && ui.spotifyCanvas)),
                        disabledReason = if (reduced) "Off while Reduce animation is on" else "Only with Animated covers or Spotify Canvas on")
                },
                Entry("Reduce animation", "motion") {
                    ToggleRow("Reduce animation", ui.reduceAnimation, { v -> AppSettings.updateUi { it.copy(reduceAnimation = v) } }, summary = "Freezes decorative motion and simplifies player and lyric transitions", icon = ImageVector.vectorResource(AppIcons.Animation))
                },
                Entry("Show tips", "tips hints help gestures swipe hold tutorial") {
                    val tipsOn by com.sonora.data.tips.Tips.enabled.collectAsState()
                    ToggleRow("Show tips", tipsOn, com.sonora.data.tips.Tips::setEnabled, summary = "A short hint the first time you meet a hidden gesture", icon = ImageVector.vectorResource(AppIcons.HelpOutline))
                },
                Entry("Show tips again", "tips hints help gestures reset again") {
                    val tipsSeen by com.sonora.data.tips.Tips.seen.collectAsState()
                    val tipsOn by com.sonora.data.tips.Tips.enabled.collectAsState()
                    NavRow("Show tips again", com.sonora.data.tips.Tips::reset,
                        summary = if (tipsSeen.isEmpty() && tipsOn) "No tip seen yet" else "Each tip shows once more, the next time it's of use",
                        icon = ImageVector.vectorResource(AppIcons.RestartAlt),
                        enabled = tipsSeen.isNotEmpty() || !tipsOn)
                },
                Entry("Lite three-dot menu", "song menu page animation performance low end") {
                    ToggleRow("Lite three-dot menu", ui.liteThreeDotMenu, { v -> AppSettings.updateUi { it.copy(liteThreeDotMenu = v) } }, summary = "Opens the song menu as a plain page, lighter on slow phones", icon = ImageVector.vectorResource(AppIcons.Speed))
                },
                Entry("Glass style", "glass liquid glass refraction apple lens web frosted blur theme material poster classic") {
                    // Both styles are Liquid Glass, in both page layouts (glass, posterGlass): without a
                    // lens (before Android 13) they're the same frost, and with blur reduced the same fill.
                    NavRow("Glass style", { d.glassStyleDialog = true }, summary = ui.glassStyle.summary, icon = ImageVector.vectorResource(AppIcons.BlurOn), value = ui.glassStyle.label,
                        enabled = liquidGlassSupported && !ui.reduceBlur,
                        disabledReason = if (ui.reduceBlur) "Solid fills while Reduce dynamic blur is on" else "Needs Android 13 or newer; frosted glass is used instead")
                },
                Entry("Choice menus", "popup sheet screen page list select choose menu dialog") {
                    NavRow("Choice menus", { d.choiceMenusDialog = true }, summary = ui.choiceMenus.summary, icon = ImageVector.vectorResource(AppIcons.Tune), value = ui.choiceMenus.label)
                },
                Entry("Frosted top edge", "status bar blur fade top scroll glass") {
                    ToggleRow("Frosted top edge", ui.frostedTopEdge, { v -> AppSettings.updateUi { it.copy(frostedTopEdge = v) } }, summary = "Pages blur and fade as they scroll under the status bar", icon = ImageVector.vectorResource(AppIcons.Gradient))
                },
                Entry("Solid system bars", "status bar navigation bar transparent edge to edge solid background") {
                    ToggleRow("Solid system bars", ui.solidSystemBars, { v -> AppSettings.updateUi { it.copy(solidSystemBars = v) } }, summary = "Gives the system bars the page's solid background", icon = ImageVector.vectorResource(AppIcons.Smartphone))
                },
                Entry("Performance profile", "battery saver drain power performance profile balanced smooth heat") {
                    NavRow("Performance profile", { d.profileDialog = true }, summary = ui.performanceProfile.summary, icon = ImageVector.vectorResource(AppIcons.Speed), value = ui.performanceProfile.label)
                },
                Entry("High performance mode", "120hz 90hz smooth fps refresh rate frame rate scrolling performance battery unrestricted lag") {
                    HighPerformanceRows(ui)
                },
                Entry("Streaks on Home", "streak badges milestones hours artists new week home") {
                    ToggleRow("Streaks on Home", ui.homeStreaks, { v -> AppSettings.updateUi { it.copy(homeStreaks = v) } },
                        summary = "Your streak, new artists and listening hours on Home", icon = ImageVector.vectorResource(AppIcons.LocalFireDepartment))
                },
                Entry("Speed dial", "home most played quick grid shortcuts favourites top") {
                    ToggleRow("Speed dial", ui.speedDial, { v -> AppSettings.updateUi { it.copy(speedDial = v) } }, summary = "Your most-played songs, albums and artists at the top of Home", icon = ImageVector.vectorResource(AppIcons.GridView))
                },
                Entry("Daylist on Home", "daylist home mix time of day morning evening card hide") {
                    ToggleRow("Daylist on Home", ui.homeDaylist, { v -> AppSettings.updateUi { it.copy(homeDaylist = v) } },
                        summary = "A mix that changes through the day, near the top of Home", icon = ImageVector.vectorResource(AppIcons.Schedule))
                },
                Entry("Podcasts", "podcasts episodes shows tab dock home hide") {
                    ToggleRow("Podcasts", ui.podcasts, { v -> AppSettings.updateUi { it.copy(podcasts = v) } },
                        summary = "The Podcasts tab and podcast rows on Home", icon = ImageVector.vectorResource(AppIcons.Podcasts))
                },
                Entry("Radio tab", "radio tab dock mixes supermix stations hide navigation") {
                    ToggleRow("Radio tab", ui.radioTab, { v -> AppSettings.updateUi { it.copy(radioTab = v) } },
                        summary = "Your mixes and live stations, in the dock", icon = ImageVector.vectorResource(AppIcons.Radio))
                },
                Entry("Wide-screen layout", "tablet foldable large screen landscape rail side navigation dock columns") {
                    ToggleRow(
                        "Wide-screen layout",
                        ui.wideLayout,
                        { v -> AppSettings.updateUi { it.copy(wideLayout = v) } },
                        summary = "Moves tabs to a side rail on wide screens",
                        icon = ImageVector.vectorResource(AppIcons.TabletAndroid),
                    )
                },
                Entry("Reduce dynamic blur", "glass frosted performance") {
                    ToggleRow("Reduce dynamic blur", ui.reduceBlur, { v -> AppSettings.updateUi { it.copy(reduceBlur = v) } }, summary = "Swaps frosted glass for solid fills across the app", icon = ImageVector.vectorResource(AppIcons.BlurOff))
                },
                Entry("Sheet style", "sheets blur theme dynamic frosted bottom sheet") {
                    NavRow("Sheet style", { d.sheetStyleDialog = true }, summary = ui.sheetStyle.summary, icon = ImageVector.vectorResource(AppIcons.BlurOn), value = ui.sheetStyle.label)
                },
                Entry("Lite mode", "performance tv old phone lag smooth light simple fast low end") {
                    ToggleRow(
                        "Lite mode",
                        ui.liteMode,
                        { v -> AppSettings.updateUi { com.sonora.data.settings.liteModeApplied(it, v) } },
                        summary = "Turns off glass, blur and animations for slower phones",
                        icon = ImageVector.vectorResource(AppIcons.Speed),
                    )
                },
                Entry("Lighter Liquid Glass", "glass performance lag smooth slow phone frame") {
                    ToggleRow(
                        "Lighter Liquid Glass",
                        com.sonora.ui.components.GlassPerformance.lite,
                        { v -> com.sonora.ui.components.GlassPerformance.choose(v) },
                        summary = "Drops heavy glass effects to keep scrolling smooth",
                        icon = ImageVector.vectorResource(AppIcons.Speed),
                    )
                },
                Entry("Haptic feedback", "vibration haptics strength tap buzz intensity") {
                    val haptics = com.sonora.ui.components.rememberHaptics()
                    SettingRow(
                        "Haptic feedback",
                        summary = com.sonora.ui.components.Haptics.label(ui.hapticStrength) +
                                if (ui.hapticStrength > 0f) " · ${(ui.hapticStrength * 100).roundToInt()}%" else " · No taps or buzzes",
                        icon = ImageVector.vectorResource(AppIcons.Vibration),
                        below = {
                            Slider(
                                value = ui.hapticStrength,
                                onValueChange = { v -> AppSettings.updateUi { it.copy(hapticStrength = (v * 10).roundToInt() / 10f) } },
                                // Let go and feel the new strength.
                                onValueChangeFinished = { haptics.press() },
                                valueRange = 0f..1f,
                                steps = 9,
                            )
                        },
                    )
                },
            ),
        )
