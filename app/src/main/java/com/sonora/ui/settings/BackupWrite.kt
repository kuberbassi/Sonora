package com.sonora.ui.settings

import java.io.IOException
import java.io.OutputStream

/** Writes and closes the selected destination, or fails if it cannot be opened. */
internal fun writeBackup(output: OutputStream?, data: ByteArray) {
    (output ?: throw IOException("Could not open the backup destination")).use { it.write(data) }
}
