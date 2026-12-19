package com.sonora.data.backup

import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.*
import org.junit.Test

class BackupRestoreTest {
    @Test fun aLaterFailureRestoresAllEarlierSections() {
        val state = mutableMapOf("settings" to "old-settings", "history" to "old-history", "library" to "old-library")
        val backup = state.keys.associateWith { JsonPrimitive("new-$it") }
        val sections = listOf("settings", "history", "library").map { key ->
            BackupSection(key, { JsonPrimitive(state.getValue(key)) }, { value ->
                if (key == "library" && value.toString().contains("new-library")) throw IllegalStateException("write failed")
                state[key] = (value as JsonPrimitive).content
            })
        }
        assertThrows(IllegalStateException::class.java) { applyBackupSections(backup, sections) }
        assertEquals("old-settings", state["settings"])
        assertEquals("old-history", state["history"])
        assertEquals("old-library", state["library"])
    }

    @Test fun rollbackAttemptsRemainingSectionsEvenIfOneRollbackFails() {
        val calls = mutableListOf<String>()
        val backup = mapOf("a" to JsonPrimitive("new"), "b" to JsonPrimitive("new"))
        val sections = listOf(
            BackupSection("a", { JsonPrimitive("old") }, { calls += "a:$it" }),
            BackupSection("b", { JsonPrimitive("old") }, { value -> calls += "b:$value"; throw IllegalStateException("failure") }),
        )
        val error = assertThrows(IllegalStateException::class.java) { applyBackupSections(backup, sections) }
        assertTrue(calls.contains("a:\"old\""))
        assertEquals(1, error.suppressed.size)
    }
}
