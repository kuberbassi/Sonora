package com.sonora.data.backup

import com.sonora.data.audiobooks.Audiobooks
import com.sonora.data.history.History
import com.sonora.data.library.LibraryStore
import com.sonora.data.settings.AppSettings
import kotlinx.serialization.json.JsonElement

internal data class BackupSection(
    val name: String,
    val snapshot: () -> JsonElement,
    val apply: (JsonElement) -> Unit,
)

/** Restore all sections after validation, attempting to undo changes if an import fails. */
fun restoreSonoraBackup(element: JsonElement) {
    val doc = validateSonoraBackup(element)
    val sections = mutableListOf(
        BackupSection("settings", AppSettings::exportJson, AppSettings::importJson),
        BackupSection("history", History::exportJson, History::importJson),
        BackupSection("library", LibraryStore::exportJson, LibraryStore::importJson),
    )
    if (doc.containsKey("audiobooks")) {
        sections.add(BackupSection("audiobooks", Audiobooks::exportProgressJson, Audiobooks::importProgressJson))
    }
    applyBackupSections(doc, sections)
}

/** Restore either a native Android v1 backup or a Desktop BackupDocument v1/v2 export. */
fun restoreAnySonoraBackup(element: JsonElement) {
    val doc = normalizeBackupForAndroid(element)
    restoreSonoraBackup(doc)
}

internal fun applyBackupSections(doc: Map<String, JsonElement>, sections: List<BackupSection>) {
    val incoming = sections.associate { it.name to requireNotNull(doc[it.name]) { "Missing backup section: ${it.name}" } }
    val previous = sections.associate { it.name to it.snapshot() }
    try {
        for (section in sections) section.apply(incoming.getValue(section.name))
    } catch (failure: Exception) {
        for (section in sections.asReversed()) {
            try {
                section.apply(previous.getValue(section.name))
            } catch (rollbackFailure: Exception) {
                failure.addSuppressed(rollbackFailure)
            }
        }
        throw failure
    }
}
