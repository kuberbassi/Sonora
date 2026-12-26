package com.sonora.ui.settings

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

internal const val MAX_BACKUP_IMPORT_BYTES: Int = 64 * 1024 * 1024

/** Writes and closes the selected destination, or fails if it cannot be opened. */
internal fun writeBackup(output: OutputStream?, data: ByteArray) {
    (output ?: throw IOException("Could not open the backup destination")).use { it.write(data) }
}

/** Reads an import stream up to [maxBytes], rejecting oversized files before risking OOM. */
internal fun readBackupBounded(input: InputStream?, maxBytes: Int = MAX_BACKUP_IMPORT_BYTES): ByteArray {
    val stream = input ?: throw IOException("Could not open the backup")
    return stream.use { src ->
        val out = ByteArrayOutputStream()
        val buf = ByteArray(16 * 1024)
        var total = 0L
        while (true) {
            val read = src.read(buf)
            if (read <= 0) break
            total += read
            if (total > maxBytes.toLong()) {
                throw IOException("Backup file exceeds maximum supported size (${maxBytes / (1024 * 1024)} MB)")
            }
            out.write(buf, 0, read)
        }
        out.toByteArray()
    }
}
