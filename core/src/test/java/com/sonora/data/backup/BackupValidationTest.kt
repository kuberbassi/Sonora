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
}
