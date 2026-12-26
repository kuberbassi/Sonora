package com.sonora.ui.settings

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.OutputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class BackupWriteTest {
    @Test fun writesTheFullBackup() {
        val output = ByteArrayOutputStream()
        val data = "backup data".toByteArray()
        writeBackup(output, data)
        assertArrayEquals(data, output.toByteArray())
    }

    @Test fun missingDestinationFailsInsteadOfReportingSuccess() {
        assertThrows(IOException::class.java) { writeBackup(null, byteArrayOf(1)) }
    }

    @Test fun writeFailureIsReported() {
        val output = object : OutputStream() {
            override fun write(b: Int) { throw IOException("write failed") }
        }
        assertThrows(IOException::class.java) { writeBackup(output, byteArrayOf(1)) }
    }

    @Test fun boundedReaderAcceptsValidBackupAndRejectsOversizedOrMissing() {
        val sample = "{\"app\":\"Sonora\"}".toByteArray()
        assertArrayEquals(sample, readBackupBounded(ByteArrayInputStream(sample), maxBytes = 64))
        assertThrows(IOException::class.java) { readBackupBounded(null, maxBytes = 64) }
        assertThrows(IOException::class.java) {
            readBackupBounded(ByteArrayInputStream(ByteArray(128)), maxBytes = 64)
        }
    }
}
