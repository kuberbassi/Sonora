package com.sonora.data.connect

import android.util.Log
import com.sonora.data.history.History
import com.sonora.data.history.PlayRecord
import com.sonora.data.together.RoomTransport
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** What a device remembers of the boxes it has said: each one's fingerprint, by day and part. */
internal interface PlaysStore {
    var said: Map<String, String>
    var lastFull: Long
    var fullInProgress: Boolean
}

internal class PrefsPlaysStore(private val prefs: android.content.SharedPreferences, private val groupAuthor: String) : PlaysStore {
    override var said: Map<String, String>
        get() = prefs.getStringSet("plays_said_$groupAuthor", null).orEmpty().mapNotNull { e -> e.split('=', limit = 2).takeIf { it.size == 2 }?.let { it[0] to it[1] } }.toMap()
        set(value) { prefs.edit().putStringSet("plays_said_$groupAuthor", value.map { "${it.key}=${it.value}" }.toSet()).apply() }
    override var lastFull: Long
        get() = prefs.getLong("plays_last_full_$groupAuthor", 0L)
        set(value) { prefs.edit().putLong("plays_last_full_$groupAuthor", value).apply() }
    override var fullInProgress: Boolean
        get() = prefs.getBoolean("plays_full_in_progress_$groupAuthor", false)
        set(value) { prefs.edit().putBoolean("plays_full_in_progress_$groupAuthor", value).apply() }
}

/**
 * Plays shared between the person's devices while Connect runs (see [PlayMail]): this device
 * says its own plays, a box a day, again when a day's plays change, and takes in the boxes the
 * others say, so Replay and Wrapped count every device's listening.
 */
internal class PlaysSync(
    private val mail: PlayMail,
    private val myId: String,
    private val transport: RoomTransport,
    private val store: PlaysStore,
    private val scope: CoroutineScope,
    private val records: () -> List<PlayRecord> = { History.records.value },
    private val merge: (List<PlayRecord>) -> Int = History::mergeShared,
    private val clock: () -> Long = System::currentTimeMillis,
    /** Between two boxes said, so a relay doesn't take a year's worth at once for flooding. */
    private val pace: Long = 300,
) {
    private val lock = Mutex()
    private val jobs = mutableListOf<Job>()
    private var lastCreated = 0L
    /** Boxes heard and not merged yet: merged together, a moment after the last. */
    private val heard = mutableListOf<PlayRecord>()
    private var mergeJob: Job? = null

    @OptIn(FlowPreview::class)
    fun start() {
        jobs += scope.launch {
            var before = 0
            transport.connected.collect { n ->
                if (before == 0 && n > 0) sayChanged()
                before = n
            }
        }
        jobs += scope.launch {
            // A play recorded here: the day's box is said again once things settle.
            History.records.drop(1).debounce(SETTLE_MS).collect { if (transport.connected.value > 0) sayChanged() }
        }
        jobs += scope.launch {
            while (true) {
                delay(CHECK_EVERY_MS)
                if (transport.connected.value > 0) sayChanged()
            }
        }
        jobs += scope.launch {
            transport.events.collect { event ->
                if (event.kind != PlayMail.KIND || event.pubkey != mail.author) return@collect
                val box = mail.open(event) ?: return@collect
                if (box.device == myId) return@collect
                synchronized(heard) { heard += PlayMailRules.records(box) }
                mergeJob?.cancel()
                mergeJob = scope.launch {
                    delay(MERGE_AFTER_MS)
                    val batch = synchronized(heard) { heard.toList().also { heard.clear() } }
                    val added = merge(batch)
                    if (added > 0) Log.i(TAG, "took in $added plays from other devices")
                }
            }
        }
    }

    fun stop() {
        jobs.forEach { it.cancel() }
        mergeJob?.cancel()
    }

    /** Says the boxes whose plays changed since they were last said; every box, now and then. */
    internal suspend fun sayChanged() = lock.withLock {
        val now = clock()
        val full = store.fullInProgress || now - store.lastFull > FULL_EVERY_MS
        if (full && !store.fullInProgress) {
            store.said = emptyMap()
            store.fullInProgress = true
        }
        val said = store.said
        val snapshot = records()
        val boxes = PlayMailRules.boxes(myId, PlayMailRules.shareable(snapshot, now)) + PlayMailRules.accountBoxes(myId, snapshot, now)
        val keys = boxes.mapTo(HashSet()) { "${it.day}/${it.part}" }
        // Days gone past the window are forgotten; a box not said yet keeps its old fingerprint.
        val next = HashMap(said.filterKeys { it in keys })
        var sent = 0
        var stopped = false
        // Newest days first: those Replay is most likely showing.
        for (box in boxes.sortedByDescending { it.day }) {
            val key = "${box.day}/${box.part}"
            val print = PlayMailRules.fingerprint(box)
            if (said[key] == print) continue
            // No relay: what's left is said once one is reached.
            val event = try {
                mail.event(box, created())
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Exception) {
                Log.w(TAG, "Could not prepare encrypted play history")
                stopped = true
                break
            }
            if (!transport.publishConfirmed(event)) { stopped = true; break }
            next[key] = print
            sent++
            if (pace > 0) delay(pace)
        }
        store.said = next
        if (full && !stopped) {
            store.lastFull = now
            store.fullInProgress = false
        }
        if (sent > 0) Log.i(TAG, "shared $sent boxes of plays")
    }

    /** Seconds, always after the last: a relay keeps the box with the later time. */
    private fun created(): Long {
        lastCreated = maxOf(clock() / 1000, lastCreated + 1)
        return lastCreated
    }

    private companion object {
        const val TAG = "PlaysSync"
        const val SETTLE_MS = 20_000L
        const val CHECK_EVERY_MS = 5 * 60_000L
        const val MERGE_AFTER_MS = 1_500L
        /** Relays forget: every box is said again this often, for a device that joins later. */
        const val FULL_EVERY_MS = 7L * 24 * 60 * 60 * 1000
    }
}
