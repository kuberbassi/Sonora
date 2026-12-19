package com.sonora.data.history

import android.os.SystemClock
import com.sonora.data.DebugLog as Log
import com.sonora.data.account.AccountStore
import com.sonora.data.innertube.Innertube
import com.sonora.data.innertube.InnertubeParser
import com.sonora.data.settings.AppSettings
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * Listens made outside Sonora (YouTube Music, or any app on the same
 * account) come into Sonora's history: Recents, Replay, the stats and the
 * mixes built from them. Sonora already reports its own plays to the
 * account; this reads the account's history back when the app comes to the
 * front, at most every few minutes, and adds what isn't here yet.
 */
object AccountHistory {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var job: Job? = null
    private var lastAt = 0L
    private const val EVERY_MS = 5 * 60_000L

    fun syncSoon(force: Boolean = false) {
        val pb = AppSettings.playback.value
        if (!pb.importAccountHistory) return
        if (!AccountStore.signedIn.value) return
        val accountId = AccountStore.accounts.value.firstOrNull { it.active }?.id ?: return
        val cookie = Innertube.cookie ?: return
        val now = SystemClock.elapsedRealtime()
        if (!force && lastAt != 0L && now - lastAt < EVERY_MS) return
        if (job?.isActive == true) return
        lastAt = now
        job = scope.launch {
            runCatching {
                val sections = InnertubeParser.parseHistory(Innertube.browse("FEmusic_history"))
                if (!AppSettings.playback.value.importAccountHistory ||
                    AccountStore.accounts.value.firstOrNull { it.active }?.id != accountId || Innertube.cookie != cookie) return@runCatching
                History.mergeAccount(sections)
            }.onFailure { Log.w("AccountHistory", "Couldn't read the account's history", it) }
        }
    }
}
