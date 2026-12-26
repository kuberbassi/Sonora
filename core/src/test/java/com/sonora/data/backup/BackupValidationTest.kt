package com.sonora.data.backup

import com.sonora.data.history.History
import com.sonora.data.library.LibraryStore
import com.sonora.data.settings.AppSettings
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class BackupValidationTest {
    private fun backup() = buildJsonObject {
        put("app", "Sonora")
        put("version", 1)
        put("settings", AppSettings.exportJson())
        put("history", History.exportJson())
        put("library", LibraryStore.exportJson())
    }

    @Test fun acceptsACompleteExport() {
        val doc = backup()
        assertEquals(doc, validateSonoraBackup(doc))
    }

    @Test fun rejectsWrongAppVersionAndMalformedHistory() {
        val doc = backup()
        fun replace(key: String, value: JsonPrimitive) = buildJsonObject {
            doc.forEach { (name, original) -> put(name, if (name == key) value else original) }
        }
        assertThrows(Exception::class.java) { validateSonoraBackup(replace("app", JsonPrimitive("Other"))) }
        assertThrows(Exception::class.java) { validateSonoraBackup(replace("version", JsonPrimitive(2))) }
        assertThrows(Exception::class.java) { validateSonoraBackup(replace("history", JsonPrimitive("broken"))) }
        val badAudiobooks = buildJsonObject { doc.forEach { (key, value) -> put(key, value) }; put("audiobooks", JsonPrimitive("broken")) }
        assertThrows(Exception::class.java) { validateSonoraBackup(badAudiobooks) }
    }

    @Test fun rejectsMalformedAndIncompleteSectionsBeforeApplyingAnything() {
        val initial = AppSettings.exportJson()
        val doc = backup()
        val bad = buildJsonObject { doc.forEach { (key, value) -> put(key, if (key == "library") JsonPrimitive("broken") else value) } }
        assertThrows(Exception::class.java) { validateSonoraBackup(bad) }
        assertThrows(Exception::class.java) { validateSonoraBackup(buildJsonObject { put("app", "Sonora"); put("version", 1) }) }
        assertEquals(initial, AppSettings.exportJson())
    }

    @Test fun stampsVerifiesChecksumAndConvertsDesktopBackupV2() {
        val stamped = stampAndroidBackupChecksum(backup())
        val summary = summarizeSonoraBackup(stamped)
        assertEquals("Android", summary.source)
        assertEquals(true, summary.checksumVerified)

        val tampered = buildJsonObject {
            stamped.forEach { (k, v) -> put(k, if (k == "version") JsonPrimitive(1) else v) }
            put("extra_tamper", JsonPrimitive(true))
        }
        assertThrows(Exception::class.java) { summarizeSonoraBackup(tampered) }

        val desktopV2 = kotlinx.serialization.json.Json.parseToJsonElement(
            """
            {
              "format": "sonora-backup",
              "schema_version": 2,
              "exported_at_ms": 1790000000000,
              "liked": [{"id": "vid00000001", "title": "Starlight", "artist": "Artist", "duration_text": "3:00", "is_explicit": false}],
              "playlists": [{"id": "pl_1", "name": "Favorites", "tracks": [{"id": "vid00000001", "title": "Starlight", "artist": "Artist", "duration_text": "3:00", "is_explicit": false}]}],
              "play_history": [
                {"track": {"id": "vid00000001", "title": "Starlight", "artist": "Artist", "duration_text": "3:00", "is_explicit": false}, "played_at_ms": 1790000000000, "heard_ms": 180000, "from_account": false},
                {"track": {"id": "vid00000001", "title": "Starlight", "artist": "Artist", "duration_text": "3:00", "is_explicit": false}, "played_at_ms": 1790000010000, "heard_ms": 5000, "from_account": false}
              ]
            }
            """.trimIndent(),
        )
        val preview = summarizeSonoraBackup(desktopV2)
        assertEquals("Desktop", preview.source)
        assertEquals(2, preview.schemaVersion)
        assertEquals(1, preview.likedCount)
        assertEquals(1, preview.playlistCount)
        assertEquals(2, preview.historyCount)
        assertEquals(3L, preview.wrappedMinutes)
        val normalized = normalizeBackupForAndroid(desktopV2)
        assertEquals(normalized, validateSonoraBackup(normalized))

        if (com.sonora.core.RustCore.available) {
            // Checksummed Desktop v2 backup verifies through RustCore and reports checksumVerified=true.
            val stampedDesktop = kotlinx.serialization.json.Json.parseToJsonElement(
                """
                {
                  "format": "sonora-backup",
                  "schema_version": 2,
                  "exported_at_ms": 1790000000000,
                  "liked": [],
                  "liked_timestamps": {},
                  "folders": [],
                  "playlists": [],
                  "followed_artists": [],
                  "play_history": [],
                  "spotify_syncs": [],
                  "settings": {},
                  "checksum_sha256": "0000000000000000000000000000000000000000000000000000000000000000"
                }
                """.trimIndent(),
            )
            assertThrows(Exception::class.java) { summarizeSonoraBackup(stampedDesktop) }
        }
    }
}
