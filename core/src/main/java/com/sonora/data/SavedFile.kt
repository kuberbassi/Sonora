package com.sonora.data

import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.util.UUID

/**
 * A file kept whole: written to a temporary file and renamed over, so a save
 * cut short never leaves half a file, one save at a time. A file that's there
 * but won't read (damaged, or from a version this one can't read) is set aside
 * rather than written over with an empty one at the next save.
 */
internal class SavedFile(val file: File, private val tag: String) {
    private val lock = Any()
    private var unreadableNotMoved = false

    /** Whether something changed that isn't on disk yet; see [flushIfDirty]. */
    @Volatile var dirty = false

    fun <T> read(empty: T, decode: (String) -> T): T = synchronized(lock) {
        if (!file.exists()) return@synchronized empty
        try {
            decode(file.readText())
        } catch (e: Exception) {
            val kept = runCatching { preserveUnreadable() }.isSuccess
            unreadableNotMoved = !kept
            DebugLog.w(tag, "Couldn't read ${file.name} (${e.javaClass.simpleName}); ${if (kept) "kept a recovery copy" else "left it"} and started empty")
            empty
        }
    }

    private fun preserveUnreadable() {
        val aside = File(file.parentFile, "${file.name}.broken-${System.currentTimeMillis()}-${UUID.randomUUID()}")
        Files.move(file.toPath(), aside.toPath(), StandardCopyOption.ATOMIC_MOVE)
    }

    fun write(text: String) = synchronized(lock) {
        dirty = true
        if (unreadableNotMoved && file.exists()) preserveUnreadable()
        unreadableNotMoved = false
        val tmp = File(file.parentFile, "${file.name}.tmp")
        FileOutputStream(tmp).use { stream ->
            stream.write(text.toByteArray(Charsets.UTF_8))
            stream.fd.sync()
        }
        // On unsupported or failed atomic replacement, leave the prior file intact
        // and propagate the error so a dirty save can be retried.
        Files.move(tmp.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
        dirty = false
    }

    /** Writes [text] now if a change is still waiting for its save. */
    fun flushIfDirty(text: () -> String) {
        if (!dirty) return
        runCatching { write(text()) }.onFailure { DebugLog.w(tag, "Couldn't save ${file.name}: ${it.message}") }
    }
}
