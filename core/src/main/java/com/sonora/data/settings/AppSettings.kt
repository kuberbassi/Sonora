package com.sonora.data.settings

import android.content.Context
import android.content.SharedPreferences
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import androidx.core.content.edit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** App-wide settings, stored as one JSON document in SharedPreferences and exposed as StateFlows so the UI and the playback service (same process) bot... */
object AppSettings {
    private var prefs: SharedPreferences? = null
    private var connectivity: ConnectivityManager? = null
    private var audio: android.media.AudioManager? = null

    // coerceInputValues: a choice a later version dropped reads back as that setting's default
    // instead of failing the whole file.
    val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; coerceInputValues = true }

    private val _state = MutableStateFlow(SettingsState())
    val state: StateFlow<SettingsState> = _state.asStateFlow()

    private val _theme = MutableStateFlow(ThemeSettings())
    val theme: StateFlow<ThemeSettings> = _theme.asStateFlow()
    private val _sound = MutableStateFlow(SoundSettings())
    val sound: StateFlow<SoundSettings> = _sound.asStateFlow()
    private val _equalizer = MutableStateFlow(EqualizerSettings())
    val equalizer: StateFlow<EqualizerSettings> = _equalizer.asStateFlow()
    private val _playback = MutableStateFlow(PlaybackSettings())
    val playback: StateFlow<PlaybackSettings> = _playback.asStateFlow()
    private val _ui = MutableStateFlow(InterfaceSettings())
    val ui: StateFlow<InterfaceSettings> = _ui.asStateFlow()
    private val _library = MutableStateFlow(LibrarySettings())
    val library: StateFlow<LibrarySettings> = _library.asStateFlow()
    private val _lyrics = MutableStateFlow(LyricsSettings())
    val lyrics: StateFlow<LyricsSettings> = _lyrics.asStateFlow()
    private val _recentSearches = MutableStateFlow<List<String>>(emptyList())
    val recentSearches: StateFlow<List<String>> = _recentSearches.asStateFlow()
    private val _recentAddonSearches = MutableStateFlow<List<String>>(emptyList())
    val recentAddonSearches: StateFlow<List<String>> = _recentAddonSearches.asStateFlow()

    /** Read by StreamResolver on every resolve: the ceiling for the network in use. */
    val effectiveAudioQuality: AudioQuality
        get() = _playback.value.let {
            val selected = if (onMeteredNetwork()) it.mobileQuality else it.wifiQuality
            if (selected != AudioQuality.AUTO) selected else {
                val caps = connectivity?.let { cm -> cm.getNetworkCapabilities(cm.activeNetwork) }
                automaticAudioQuality(caps?.linkDownstreamBandwidthKbps ?: 0)
            }
        }

    /** Whether the phone has a working internet connection right now. */
    fun isOnline(): Boolean {
        val cm = connectivity ?: return true
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) &&
                caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
    }

    /** Whether sound goes to the phone's own speaker: no headphones, Bluetooth audio, USB, HDMI, dock or line output is connected. */
    fun onPhoneSpeaker(): Boolean {
        val outputs = audio?.getDevices(android.media.AudioManager.GET_DEVICES_OUTPUTS) ?: return false
        // What GET_DEVICES_OUTPUTS lists are all outputs: no isSink check needed.
        return outputs.none { it.type in com.sonora.playback.AudioOutputs.EXTERNAL }
    }

    /** On mobile data or another metered network; Wi-Fi under a VPN counts as Wi-Fi. */
    fun onMeteredNetwork(): Boolean {
        val cm = connectivity ?: return false
        cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        return !com.sonora.data.UnmeteredNetwork.available(cm)
    }

    /** The lowest video bitrate worth sustaining, in kbps: below it a picture is not worth its stalls. */
    private const val VIDEO_CEILING_MIN_KBPS = 400

    /** The highest video bitrate a connection is ever asked to sustain, in kbps. */
    private const val VIDEO_CEILING_MAX_KBPS = 12_000

    /** The video bitrate assumed when a metered connection publishes no estimate, in kbps. */
    private const val VIDEO_CEILING_FALLBACK_KBPS = 2_500

    /** The video bitrate the current connection can be asked to sustain, in kbps: the link's own downstream estimate, discounted by a third, so a music vi... */
    fun videoCeilingKbps(): Int {
        val cm = connectivity ?: return VIDEO_CEILING_FALLBACK_KBPS
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return VIDEO_CEILING_FALLBACK_KBPS
        val downstream = if (android.os.Build.VERSION.SDK_INT >= 29) caps.linkDownstreamBandwidthKbps else 0
        if (downstream > 0) return (downstream * 7 / 10).coerceIn(VIDEO_CEILING_MIN_KBPS, VIDEO_CEILING_MAX_KBPS)
        return if (com.sonora.data.UnmeteredNetwork.available(cm)) Int.MAX_VALUE else VIDEO_CEILING_FALLBACK_KBPS
    }

    fun init(context: Context) {
        // A change still waiting to be written goes to the store it was made against first.
        flush()
        val p = context.getSharedPreferences("settings", Context.MODE_PRIVATE)
        prefs = p
        connectivity = context.getSystemService(ConnectivityManager::class.java)
        audio = context.getSystemService(android.media.AudioManager::class.java)
        val saved = p.getString(K_STATE, null)?.let { runCatching { json.parseToJsonElement(it) }.getOrNull() }
        val migrated = saved?.let(::migrateGlassStyle)
        val stored = migrated?.let { runCatching { json.decodeFromJsonElement(SettingsState.serializer(), it) }.getOrNull() }
        publish(stored ?: migrateLegacy(p))
        // Moved to the new glass style: written back at once, so it's moved only this once
        // and a later choice of the old default (now Frosted) is kept.
        if (stored != null && migrated !== saved) {
            dirty.set(true)
            persistJob = persistScope.launch { persistNow() }
        }
    }

    private fun publish(stored: SettingsState) {
        // Curves saved by the seven-band equalizer are redrawn on fifteen bands.
        val s = if (stored.equalizer.bands.size == EQ_BANDS_HZ.size) stored
        else stored.copy(equalizer = stored.equalizer.copy(bands = resampleBands(stored.equalizer.bands)))
        _state.value = s
        _theme.value = s.theme
        _sound.value = s.sound
        _equalizer.value = s.equalizer
        _playback.value = s.playback
        _ui.value = s.ui
        _library.value = s.library
        _lyrics.value = s.lyrics
        _recentSearches.value = s.recentSearches
        _recentAddonSearches.value = s.recentAddonSearches
    }

    // Settings arrive in bursts - a slider drag fires dozens of updates a second - so a change is published at once (the UI and the sound effects stay li...
    private val persistScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    @Volatile private var persistJob: Job? = null
    private val dirty = java.util.concurrent.atomic.AtomicBoolean(false)

    private fun persistNow() {
        if (!dirty.getAndSet(false)) return
        val p = prefs ?: return
        p.edit { putString(K_STATE, json.encodeToString(SettingsState.serializer(), _state.value)) }
    }

    /** Writes a change still waiting on the delay. */
    fun flush() {
        persistJob?.cancel()
        persistNow()
    }

    private fun update(transform: (SettingsState) -> SettingsState) {
        publish(transform(_state.value))
        dirty.set(true)
        persistJob?.cancel()
        persistJob = persistScope.launch {
            delay(600)
            persistNow()
        }
    }

    fun updateTheme(t: (ThemeSettings) -> ThemeSettings) = update { it.copy(theme = t(it.theme)) }
    fun updateSound(t: (SoundSettings) -> SoundSettings) = update { it.copy(sound = t(it.sound)) }
    fun updateEqualizer(t: (EqualizerSettings) -> EqualizerSettings) = update { it.copy(equalizer = t(it.equalizer)) }
    fun updatePlayback(t: (PlaybackSettings) -> PlaybackSettings) = update { it.copy(playback = t(it.playback)) }
    fun updateUi(t: (InterfaceSettings) -> InterfaceSettings) = update { it.copy(ui = t(it.ui)) }
    /** A change that spans more than one group of settings, made at once. */
    fun updateAll(t: (SettingsState) -> SettingsState) = update(t)
    fun updateLibrary(t: (LibrarySettings) -> LibrarySettings) = update { it.copy(library = t(it.library)) }
    fun updateLyrics(t: (LyricsSettings) -> LyricsSettings) = update { it.copy(lyrics = t(it.lyrics)) }

    /** Sets [videoId]'s lyrics offset; 0 clears it, unless [keepZero] (a 0 that overrides the automatic shift). */
    fun setLyricsOffset(videoId: String, ms: Long, keepZero: Boolean = false) = updateLyrics { l ->
        l.copy(offsets = if (ms == 0L && !keepZero) l.offsets - videoId else (l.offsets + (videoId to ms)).entries.toList().takeLast(500).associate { it.toPair() })
    }

    /** Pins [videoId]'s lyrics to [source]; null goes back to the usual order. */
    fun setLyricsSource(videoId: String, source: LyricsSource?) = updateLyrics { l ->
        l.copy(chosen = if (source == null) l.chosen - videoId else (l.chosen - videoId + (videoId to source)).entries.toList().takeLast(500).associate { it.toPair() })
    }

    fun setAutoplay(enabled: Boolean) = updatePlayback { it.copy(autoplay = enabled) }

    fun addRecentSearch(query: String) = update { s ->
        s.copy(recentSearches = (listOf(query) + s.recentSearches.filterNot { it.equals(query, true) }).take(MAX_RECENT))
    }

    fun removeRecentSearch(query: String) = update { it.copy(recentSearches = it.recentSearches - query) }

    fun clearRecentSearches() = update { it.copy(recentSearches = emptyList()) }

    fun addRecentAddonSearch(query: String) = update { s ->
        s.copy(recentAddonSearches = (listOf(query) + s.recentAddonSearches.filterNot { it.equals(query, true) }).take(MAX_RECENT))
    }

    fun removeRecentAddonSearch(query: String) = update { it.copy(recentAddonSearches = it.recentAddonSearches - query) }

    fun clearRecentAddonSearches() = update { it.copy(recentAddonSearches = emptyList()) }

    fun exportJson(): JsonElement = json.encodeToJsonElement(SettingsState.serializer(), _state.value)

    fun importJson(element: JsonElement) {
        // A backup made before the glass styles were renamed moves to the new default as an update would.
        val s = json.decodeFromJsonElement(SettingsState.serializer(), migrateGlassStyle(element))
        update { s }
    }

    /** Settings saved by the previous version, one key per value. */
    private fun migrateLegacy(p: SharedPreferences): SettingsState {
        fun <E : Enum<E>> enumOf(values: Array<E>, name: String?, default: E): E =
            values.firstOrNull { it.name == name } ?: default
        if (!p.contains("theme_mode")) return SettingsState()
        return SettingsState(
            theme = ThemeSettings(
                mode = enumOf(ThemeMode.entries.toTypedArray(), p.getString("theme_mode", null), ThemeMode.SYSTEM),
                dynamicColor = p.getBoolean("dynamic_color", false),
                seedColor = p.getInt("seed_color", SEED_COLORS.first()),
                paletteStyle = PaletteStyleOption.fromSaved(p.getString("palette_style", null)),
                pureBlack = p.getBoolean("pure_black", true),
                colorFromArtwork = p.getBoolean("color_from_artwork", true),
                playerBackground = enumOf(PlayerBackground.entries.toTypedArray(), p.getString("player_background", null), PlayerBackground.BLUR),
            ),
            sound = SoundSettings(
                speed = p.getFloat("sound_speed", 1f),
                pitch = p.getFloat("sound_pitch", 1f),
                reverb = enumOf(ReverbLevel.entries.toTypedArray(), p.getString("sound_reverb", null), ReverbLevel.OFF),
                bassBoost = p.getInt("sound_bass", 0),
            ),
            playback = PlaybackSettings(autoplay = p.getBoolean("autoplay", true)),
            recentSearches = p.getString("recent_searches", null)?.split('\u001F')?.filter { it.isNotBlank() }.orEmpty(),
        )
    }

    private const val MAX_RECENT = 12
    private const val K_STATE = "state_v2"
}



/** Move the former default to Matt Brushed Metal once, preserving explicit Frosted choices. */
fun migrateGlassStyle(saved: JsonElement): JsonElement {
    val root = saved as? JsonObject ?: return saved
    val ui = root["ui"] as? JsonObject ?: return saved
    val version = (ui["glassStyleVersion"] as? JsonPrimitive)?.content?.toIntOrNull()
    if (version != null && version >= GLASS_STYLE_VERSION) return saved
    val movedUi = buildMap {
        putAll(ui)
        if (version == null || (ui["glassStyle"] as? JsonPrimitive)?.content == GlassStyle.WEB.name) {
            put("glassStyle", JsonPrimitive(GlassStyle.MATTE.name))
        }
        put("glassStyleVersion", JsonPrimitive(GLASS_STYLE_VERSION))
    }
    return JsonObject(root + ("ui" to JsonObject(movedUi)))
}

/** The settings the Material look changes, kept so turning it off gives them back as they were. */
@Serializable
data class MaterialSwitches(
    val reduceBlur: Boolean,
    val frostedTopEdge: Boolean,
    val coverGlow: Boolean,
    val solidSystemBars: Boolean,
    val sheetStyle: SheetStyle,
    val listBackground: ListBackground,
    val pageButtons: PageButtons,
    val dynamicColor: Boolean,
    val colorFromArtwork: Boolean,
    /** Saved before the Material look set the wavy seek bar; absent in older saves, where it was off. */
    val wavySeekbar: Boolean = false,
    /** Saved before the Material look gave dark theme its tinted surfaces; absent in older saves, the default (on). */
    val pureBlack: Boolean = true,
)

/** [s] with the Material look turned [on] or off. */
fun materialLookApplied(s: SettingsState, on: Boolean): SettingsState {
    val ui = s.ui
    val theme = s.theme
    if (on) {
        if (ui.materialLook) return s
        val kept = MaterialSwitches(
            reduceBlur = ui.reduceBlur, frostedTopEdge = ui.frostedTopEdge, coverGlow = ui.coverGlow,
            solidSystemBars = ui.solidSystemBars, sheetStyle = ui.sheetStyle, listBackground = ui.listBackground,
            pageButtons = ui.pageButtons, dynamicColor = theme.dynamicColor, colorFromArtwork = theme.colorFromArtwork,
            wavySeekbar = ui.wavySeekbar, pureBlack = theme.pureBlack,
        )
        return s.copy(
            // Dark theme's surfaces tinted with the scheme's colour, as Material 3 Expressive's are,
            // rather than pure black with grey cards.
            theme = theme.copy(dynamicColor = true, colorFromArtwork = false, pureBlack = false),
            ui = ui.copy(
                materialLook = true, materialSnapshot = kept,
                reduceBlur = true, frostedTopEdge = false, coverGlow = false, solidSystemBars = true,
                sheetStyle = SheetStyle.THEME, listBackground = ListBackground.PLAIN, pageButtons = PageButtons.ACCENT,
                // Material 3 Expressive's wavy progress, unless Lite mode has motion pared back.
                wavySeekbar = ui.wavySeekbar || !ui.liteMode,
            ),
        )
    }
    val kept = ui.materialSnapshot ?: return s.copy(ui = ui.copy(materialLook = false))
    return s.copy(
        theme = theme.copy(dynamicColor = kept.dynamicColor, colorFromArtwork = kept.colorFromArtwork, pureBlack = kept.pureBlack),
        ui = ui.copy(
            materialLook = false, materialSnapshot = null,
            reduceBlur = kept.reduceBlur, frostedTopEdge = kept.frostedTopEdge, coverGlow = kept.coverGlow,
            solidSystemBars = kept.solidSystemBars, sheetStyle = kept.sheetStyle, listBackground = kept.listBackground,
            pageButtons = kept.pageButtons, wavySeekbar = kept.wavySeekbar,
        ),
    )
}

/** [ui] as Lite mode sets it ([on]) or as it's set without it. */
/** The switches Lite mode turns off, kept so turning it off gives them back as they were. */
@Serializable
data class LiteSwitches(
    val reduceBlur: Boolean,
    val frostedTopEdge: Boolean,
    val coverGlow: Boolean,
    val movingCover: Boolean,
    val homeMovingCovers: Boolean,
    val blurLyrics: Boolean,
    val wavySeekbar: Boolean,
    val openingAnimation: Boolean,
    val animatedCovers: Boolean,
    val spotifyCanvas: Boolean,
)

fun liteModeApplied(ui: InterfaceSettings, on: Boolean): InterfaceSettings {
    return if (on) ui.copy(
        liteMode = true,
        liteSnapshot = ui.liteSnapshot ?: LiteSwitches(
            reduceBlur = ui.reduceBlur, frostedTopEdge = ui.frostedTopEdge, coverGlow = ui.coverGlow,
            movingCover = ui.movingCover, homeMovingCovers = ui.homeMovingCovers, blurLyrics = ui.blurLyrics,
            wavySeekbar = ui.wavySeekbar, openingAnimation = ui.openingAnimation,
            animatedCovers = ui.animatedCovers, spotifyCanvas = ui.spotifyCanvas,
        ),
        reduceBlur = true, frostedTopEdge = false, coverGlow = false,
        movingCover = false, homeMovingCovers = false, blurLyrics = false, wavySeekbar = false, openingAnimation = false,
        animatedCovers = false, spotifyCanvas = false,
    ) else {
        val s = ui.liteSnapshot
        if (s != null) ui.copy(
            liteMode = false, liteSnapshot = null,
            reduceBlur = s.reduceBlur, frostedTopEdge = s.frostedTopEdge, coverGlow = s.coverGlow,
            movingCover = s.movingCover, homeMovingCovers = s.homeMovingCovers, blurLyrics = s.blurLyrics,
            wavySeekbar = s.wavySeekbar, openingAnimation = s.openingAnimation,
            animatedCovers = s.animatedCovers, spotifyCanvas = s.spotifyCanvas,
        ) else if (ui.liteMode) {
            // Lite was turned on before snapshots existed: the defaults are all there is to go back to.
            val d = InterfaceSettings()
            ui.copy(
                liteMode = false, reduceBlur = d.reduceBlur, frostedTopEdge = d.frostedTopEdge, coverGlow = d.coverGlow,
                movingCover = d.movingCover, homeMovingCovers = d.homeMovingCovers, blurLyrics = d.blurLyrics,
                wavySeekbar = d.wavySeekbar, openingAnimation = d.openingAnimation,
                animatedCovers = d.animatedCovers, spotifyCanvas = d.spotifyCanvas,
            )
        } else ui.copy(liteMode = false)
    }
}
