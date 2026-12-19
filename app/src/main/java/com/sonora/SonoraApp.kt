package com.sonora

import android.app.Application
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.disk.DiskCache
import coil3.memory.MemoryCache
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import coil3.request.crossfade
import com.sonora.data.Http
import com.sonora.data.MusicRepository
import com.sonora.data.subsonic.Subsonic
import com.sonora.ui.ScreenCache
import okio.Path.Companion.toOkioPath
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.launch

class SonoraApp : Application(), SingletonImageLoader.Factory {
    private val startupScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var cachedHome: Deferred<Unit>? = null

    internal suspend fun awaitCachedHome() {
        cachedHome?.await()
    }

    /**
     * Artwork on the app's shared HTTP client (warm connections to Google's
     * image hosts), a fifth of memory for decoded images and 100 MB on disk,
     * with a short cross-fade as each one lands.
     */
    override fun newImageLoader(context: PlatformContext): ImageLoader =
        ImageLoader.Builder(context)
            .components {
                // The same picture asked for several times at once is downloaded once.
                add(com.sonora.ui.components.OneFetchPerImage())
                add(OkHttpNetworkFetcherFactory(callFactory = { Http.client }))
                add(coil3.svg.SvgDecoder.Factory())
                add(coil3.map.Mapper<String, String> { data, _ -> com.sonora.data.library.LibraryArtwork.local(data) })
                // A cover on your own server is stored without credentials; sign it here.
                add(coil3.map.Mapper<String, String> { data, _ -> if (Subsonic.isCoverRef(data)) Subsonic.resolveCover(data) else null })
            }
            .memoryCache { MemoryCache.Builder().maxSizePercent(context, 0.2).build() }
            .diskCache {
                DiskCache.Builder()
                    .directory(context.cacheDir.resolve("image_cache").toOkioPath())
                    .maxSizeBytes(100L * 1024 * 1024)
                    .build()
            }
            .crossfade(200)
            .build()

    override fun onCreate() {
        super.onCreate()
        // First, so a crash anywhere after this is kept for Export diagnostics.
        com.sonora.data.CrashLog.install(this)
        // The listener's country for YouTube's suggestions, also when the app starts from
        // Android Auto or the widget and the activity (which sets it again) never opens.
        com.sonora.data.innertube.Innertube.regionOverride = com.sonora.data.UserCountry.quick(this)
        // The home-screen widget follows the shared player service.
        com.sonora.data.AppHooks.onPlayerChanged = { context, player ->
            com.sonora.widget.NowPlayingWidget.refresh(context, player)
            com.sonora.lyrics.LyricsOutside.onPlayer(player)
        }
        // The notification's covers through the app's image cache, shared with the player's.
        com.sonora.playback.PlaybackHooks.sessionArtwork = { SessionArtwork(it) }
        com.sonora.data.AppHooks.onPlayerStopped = { context ->
            com.sonora.widget.NowPlayingWidget.stopped(context)
            com.sonora.lyrics.LyricsOutside.onPlayer(null)
        }
        java.util.Locale.setDefault(com.sonora.ui.theme.AppLanguages.wrap(this).resources.configuration.locales[0])
        // The words on every screen, in the chosen language (the phone's own when none is chosen).
        com.sonora.i18n.Tr.use(this, com.sonora.ui.theme.AppLanguages.selected(this).tag)
        // Telegram as a music source runs on TDLib, which only the phone app carries, and only a
        // build with the library in it (see third_party/tdlib): without it Telegram shows as unavailable.
        if (com.sonora.telegram.TdlibPresence.packaged(this)) {
            com.sonora.data.telegram.Telegram.clientFactory = { com.sonora.telegram.TdlTelegramClient() }
        }
        com.sonora.data.Core.init(this)
        // Tips at first use: which were seen, and none while the welcome is up.
        com.sonora.data.tips.Tips.init(this)
        com.sonora.data.tips.Tips.welcoming = {
            com.sonora.data.settings.AppSettings.ui.value.welcome == com.sonora.data.settings.WelcomeState.DUE
        }
        // Settings › Equalizer › Each output its own: follows the output from now on.
        com.sonora.playback.OutputEqualizer.start(this)
        // A launcher icon that's no longer offered (Kitty, Chef, Ember) becomes Classic.
        com.sonora.ui.settings.retireAppIcons(this)
        // The icon's long-press shortcuts, published again only for a new version or language.
        com.sonora.ui.LauncherShortcuts.update(this)
        // The "What's this song?" widget's tap: the card over other apps, or the app, as allowed now.
        startupScope.launch { com.sonora.widget.RecognizeWidget.refresh(this@SonoraApp) }
        // Lyrics on widgets and floating over other apps; each does nothing until turned on.
        com.sonora.lyrics.FloatingLyrics.install(this)
        com.sonora.lyrics.LyricsOutside.install(this, com.sonora.widget.WidgetLyrics, com.sonora.lyrics.FloatingLyrics)
        // Spotify's personal song radio, when Spotify is connected; the cookie stays with the WebView.
        com.sonora.data.spotify.SpotifyWebPlayer.account = {
            if (com.sonora.ui.spotify.SpotifyConnection.connected.value) com.sonora.ui.spotify.SpotifyConnection.cookie() else null
        }
        // Last session's Home, shown at once and refreshed in the background.
        // Kept under the country and language it was made for: opened somewhere else, Home is fetched afresh.
        val engine = com.sonora.data.settings.AppSettings.playback.value.recommender
        val restore = MusicRepository.restoreHomeAsync(this)
        cachedHome = startupScope.async {
            restore.await()?.let { saved ->
                val key = com.sonora.ui.home.homeCacheKey(engine, saved.locale)
                ScreenCache.put(key, saved.shelves, at = saved.savedAt)
            }
        }
        // After history, library, downloads and account: they tell an existing user from a new one.
        com.sonora.data.Welcome.settle(this)
    }

    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        // The phone's language changed: follow it, when the app is set to.
        com.sonora.i18n.Tr.use(this, com.sonora.ui.theme.AppLanguages.selected(this).tag)
        com.sonora.ui.LauncherShortcuts.update(this)
    }
}
