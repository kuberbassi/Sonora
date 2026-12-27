package com.sonora.data

import android.app.Application
import com.sonora.data.account.AccountStore
import com.sonora.data.autoeq.AutoEq
import com.sonora.data.covers.AlbumCovers
import com.sonora.data.download.Downloads
import com.sonora.data.history.History
import com.sonora.data.innertube.InnerTubeXResolver
import com.sonora.data.innertube.UpgradedTracks
import com.sonora.data.lastfm.LastFm
import com.sonora.data.library.LibraryStore
import com.sonora.data.listenbrainz.ListenBrainz
import com.sonora.data.settings.AppSettings
import com.sonora.data.subsonic.Subsonic
import com.sonora.playback.QueueStore

/** Starts the shared services, in the order they depend on each other. */
object Core {
    /**
     * [phone] is false on the watch, which leaves out what only the phone
     * and TV app does: new-release alerts, update checks and usage counts.
     */
    @androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
    fun init(app: Application, phone: Boolean = true, form: String = if (phone) "phone" else "tv") {
        // Media3's warnings and errors (a failed load, a decoder that won't
        // start) into the app's own log as well as logcat, for "Copy log".
        androidx.media3.common.util.Log.setLogger(object : androidx.media3.common.util.Log.Logger {
            private val system = androidx.media3.common.util.Log.Logger.DEFAULT
            override fun d(tag: String, message: String, throwable: Throwable?) = system.d(tag, message, throwable)
            override fun i(tag: String, message: String, throwable: Throwable?) = system.i(tag, message, throwable)
            override fun w(tag: String, message: String, throwable: Throwable?) {
                AppLog.add('W', tag, message, throwable)
                system.w(tag, message, throwable)
            }
            override fun e(tag: String, message: String, throwable: Throwable?) {
                AppLog.add('E', tag, message, throwable)
                system.e(tag, message, throwable)
            }
        })
        AppSettings.init(app)
        com.sonora.core.RustCore.init(app)
        DataPolicy.init(app)
        com.sonora.data.lyrics.LyricsTranslator.init(app)
        com.sonora.data.config.RemoteConfig.init(app)
        com.sonora.data.addons.AddonStore.init(app)
        com.sonora.data.addons.AddonOutput.init(app)
        com.sonora.data.addons.AddonStore.onChanged = com.sonora.data.lossless.ExternalStreams::retryLookups
        History.init(app)
        com.sonora.data.history.ListenedCollections.init(app)
        com.sonora.data.covers.ArtistPhotos.init(app)
        com.sonora.data.metadata.ArtistGenres.init(app)
        com.sonora.data.history.MixSnapshots.init(app)
        com.sonora.data.reco.HomeEngagement.init(app)
        LoudnessStore.init(app)
        UpgradedTracks.init(app)
        QueueStore.init(app)
        com.sonora.data.together.Together.init(app)
        com.sonora.data.connect.Connect.init(app, form)
        LastFm.init(app)
        Subsonic.init(app)
        // Only where the app set a Telegram client (the phone); a no-op elsewhere.
        com.sonora.data.telegram.Telegram.init(app)
        ListenBrainz.init(app)
        com.sonora.data.discord.DiscordRpc.init(app)
        com.sonora.data.config.HomeDismissals.init(app)
        com.sonora.data.reco.TasteModel.init(app)
        com.sonora.data.reco.ListeningHabits.init(app)
        com.sonora.data.reco.SongTraitStore.init(app)
        com.sonora.data.reco.PlaylistListens.init(app)
        com.sonora.data.audiobooks.Audiobooks.init(app)
        com.sonora.data.radio.Radio.init(app)
        if (phone) {
            com.sonora.data.addons.AddonRefreshWorker.schedule(app)
            com.sonora.data.releases.NewReleases.init(app)
            com.sonora.data.UpdateCheck.init(app)
            com.sonora.data.UpdateLock.init(app)
            com.sonora.data.UpdateCheck.schedule(app)
        }
        // Spotify sign-in is gone; drop any tokens an earlier version kept.
        app.deleteSharedPreferences("spotify")
        // The waveform seek bar is gone; drop the waveforms an earlier version saved.
        java.io.File(app.filesDir, "waveforms").takeIf { it.exists() }?.let { dir -> Thread { dir.deleteRecursively() }.start() }
        com.sonora.data.podcasts.Podcasts.init(app)
        com.sonora.data.library.ResumePoints.init(app)
        com.sonora.data.innertube.VideoAvailability.init(app)
        AlbumCovers.init(app)
        com.sonora.data.spotify.SpotifyWebPlayer.init(app)
        com.sonora.data.spotify.SpotifySync.init(app)
        AutoEq.init(app)
        // Not on a watch: nothing there reads the kept covers, and at every start it went through the
        // whole library's (a hash and a file each) and fetched the missing ones at full size.
        if (form != "watch") com.sonora.data.library.LibraryArtwork.init(app)
        LibraryStore.init(app)
        Downloads.init(app)
        com.sonora.data.lyrics.LyricsDisk.init(app)
        com.sonora.data.lossless.SaavnMatches.init(app)
        com.sonora.playback.PreloadPlanner.init(app)
        if (phone) com.sonora.data.download.SmartDownloads.init(app)
        com.sonora.data.download.DownloadedLists.init(app)
        AccountStore.init(app, KeystoreSealer("sonora.account.session"))
        com.sonora.data.library.LibraryCache.init(app)
        // After library and account: it sends playlist changes still waiting, when signed in.
        com.sonora.data.library.PlaylistSync.init(app)
        // On a watch a little after it opens: the whole liked list, page by page, took the CPU from its first screens.
        com.sonora.data.library.LikedSync.init(startAfterMs = if (form == "watch") 20_000 else 0)
        // After the account and the followed artists: it keeps them in step with YouTube Music's subscriptions.
        if (phone) com.sonora.data.releases.ArtistSync.init(app)
        com.sonora.data.innertube.StreamResolver.init(app)
        InnerTubeXResolver.init(app)
    }

    /**
     * Saves at once what's still waiting for its save (each store waits a moment
     * after a change, so a run of changes is written once): the app is leaving
     * the screen or the player is closing, and the process may go any moment.
     */
    fun flush() {
        LibraryStore.flush()
        History.flush()
        com.sonora.data.history.ListenedCollections.flush()
        Downloads.flush()
        com.sonora.data.telegram.Telegram.flush()
        com.sonora.data.settings.AppSettings.flush()
    }
}
