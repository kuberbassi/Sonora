package com.sonora.data.backup

import com.sonora.data.audiobooks.Audiobooks
import com.sonora.data.history.PlayRecord
import com.sonora.data.library.LibraryDocument
import com.sonora.data.settings.AppSettings
import com.sonora.data.settings.SettingsState
import com.sonora.data.settings.migrateGlassStyle
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive

/** Decode all sections before an import changes any live data. */
fun validateSonoraBackup(element: JsonElement): JsonObject {
    val doc = element as? JsonObject ?: error("Not a Sonora export")
    require(doc["app"]?.jsonPrimitive?.contentOrNull == "Sonora") { "Not a Sonora export" }
    require(doc["version"]?.jsonPrimitive?.intOrNull == 1) { "Unsupported backup version" }
    val settings = requireNotNull(doc["settings"]) { "Backup is missing settings" }
    val history = requireNotNull(doc["history"]) { "Backup is missing history" }
    val library = requireNotNull(doc["library"]) { "Backup is missing library" }
    AppSettings.json.decodeFromJsonElement(SettingsState.serializer(), migrateGlassStyle(settings))
    val json = Json { ignoreUnknownKeys = true }
    json.decodeFromJsonElement(ListSerializer(PlayRecord.serializer()), history)
    json.decodeFromJsonElement(LibraryDocument.serializer(), library)
    doc["audiobooks"]?.let(Audiobooks::validateProgressJson)
    return doc
}
