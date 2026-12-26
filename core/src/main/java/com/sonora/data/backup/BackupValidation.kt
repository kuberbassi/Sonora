package com.sonora.data.backup

import com.sonora.data.audiobooks.Audiobooks
import com.sonora.data.history.PlayRecord
import com.sonora.data.library.LibraryDocument
import com.sonora.data.library.LocalPlaylist
import com.sonora.data.library.SongRef
import com.sonora.data.settings.AppSettings
import com.sonora.data.settings.SettingsState
import com.sonora.data.settings.migrateGlassStyle
import java.security.MessageDigest
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

data class BackupPreviewSummary(
    val source: String,
    val schemaVersion: Int,
    val likedCount: Int,
    val playlistCount: Int,
    val historyCount: Int,
    val wrappedMinutes: Long,
    val checksumVerified: Boolean,
    val warnings: List<String>,
)

/** Computes a deterministic SHA-256 hex digest over the document without `checksum_sha256`. */
fun computeBackupChecksumSha256(doc: JsonObject): String {
    val canonical = buildJsonObject {
        doc.forEach { (k, v) -> if (k != "checksum_sha256") put(k, v) }
    }
    val bytes = canonical.toString().toByteArray(Charsets.UTF_8)
    return MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
}

/** Stamps an exported Android backup JSON with a SHA-256 integrity checksum. */
fun stampAndroidBackupChecksum(doc: JsonObject): JsonObject = buildJsonObject {
    doc.forEach { (k, v) -> if (k != "checksum_sha256") put(k, v) }
    put("checksum_sha256", computeBackupChecksumSha256(doc))
}

private fun verifyOptionalChecksum(doc: JsonObject): Boolean {
    val expected = doc["checksum_sha256"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
    if (expected.isEmpty()) return false
    val actual = computeBackupChecksumSha256(doc)
    require(actual.equals(expected, ignoreCase = true)) {
        "Backup checksum mismatch: file may be corrupted or modified"
    }
    return true
}

/** Decode all sections before an import changes any live data. */
fun validateSonoraBackup(element: JsonElement): JsonObject {
    val doc = element as? JsonObject ?: error("Not a Sonora export")
    require(doc["app"]?.jsonPrimitive?.contentOrNull == "Sonora") { "Not a Sonora export" }
    require(doc["version"]?.jsonPrimitive?.intOrNull == 1) { "Unsupported backup version" }
    verifyOptionalChecksum(doc)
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

private fun isDesktopBackup(doc: JsonObject): Boolean =
    doc["format"]?.jsonPrimitive?.contentOrNull == "sonora-backup"

private fun desktopTrackToSongRef(el: JsonElement): SongRef? {
    val obj = el as? JsonObject ?: return null
    val id = obj["id"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() } ?: return null
    val title = obj["title"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() } ?: id
    val artist = obj["artist"]?.jsonPrimitive?.contentOrNull.orEmpty()
    return SongRef(
        videoId = id,
        title = title,
        artist = artist,
        thumbnailUrl = obj["thumbnail_url"]?.jsonPrimitive?.contentOrNull,
        durationText = obj["duration_text"]?.jsonPrimitive?.contentOrNull,
        albumName = obj["album_name"]?.jsonPrimitive?.contentOrNull,
        explicit = obj["is_explicit"]?.jsonPrimitive?.booleanOrNull,
    )
}

/**
 * Converts a Desktop BackupDocument v1/v2 export into Android's validated backup structure
 * so users can restore playlists, liked songs, and multi-year Wrapped history across platforms.
 * Current Android settings are preserved to avoid clobbering mobile-specific preferences.
 */
fun normalizeBackupForAndroid(element: JsonElement): JsonObject {
    val doc = element as? JsonObject ?: error("Not a Sonora export")
    if (!isDesktopBackup(doc)) return validateSonoraBackup(doc)
    val ver = doc["schema_version"]?.jsonPrimitive?.intOrNull ?: 0
    require(ver in 1..2) { "Unsupported desktop backup schema version: $ver" }
    var rustChecksumVerified = false
    if (com.sonora.core.RustCore.available) {
        val raw = doc.toString()
        val summaryEl = requireNotNull(com.sonora.core.RustCore.dispatchData("backup_validate", raw)) {
            "Desktop backup failed RustCore validation"
        }
        rustChecksumVerified = (summaryEl as? JsonObject)
            ?.get("checksum_verified")?.jsonPrimitive?.booleanOrNull == true
    } else if (!doc["checksum_sha256"]?.jsonPrimitive?.contentOrNull.isNullOrBlank()) {
        error("Cannot verify desktop backup checksum without RustCore")
    }
    val json = Json { ignoreUnknownKeys = true }
    val likedRefs = (doc["liked"] as? JsonArray).orEmpty().mapNotNull(::desktopTrackToSongRef)
    val playlists = (doc["playlists"] as? JsonArray).orEmpty().mapNotNull { plEl ->
        val pl = plEl as? JsonObject ?: return@mapNotNull null
        val id = pl["id"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() } ?: return@mapNotNull null
        val name = pl["name"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() } ?: return@mapNotNull null
        val songs = (pl["tracks"] as? JsonArray).orEmpty().mapNotNull(::desktopTrackToSongRef)
        val createdAt = pl["updated_at_ms"]?.jsonPrimitive?.longOrNull?.takeIf { it > 0L } ?: System.currentTimeMillis()
        LocalPlaylist(
            id = id,
            name = name,
            songs = songs,
            createdAt = createdAt,
            spotifyRevision = pl["spotify_revision"]?.jsonPrimitive?.contentOrNull,
            coverUrl = pl["cover_url"]?.jsonPrimitive?.contentOrNull,
        )
    }
    val historyRecords = (doc["play_history"] as? JsonArray).orEmpty().mapNotNull { rowEl ->
        val row = rowEl as? JsonObject ?: return@mapNotNull null
        val track = row["track"]?.let(::desktopTrackToSongRef) ?: return@mapNotNull null
        val playedAt = row["played_at_ms"]?.jsonPrimitive?.longOrNull ?: return@mapNotNull null
        val heard = row["heard_ms"]?.jsonPrimitive?.longOrNull?.coerceAtLeast(0L) ?: 0L
        PlayRecord(
            videoId = track.videoId,
            title = track.title,
            artist = track.artist,
            thumbnailUrl = track.thumbnailUrl,
            durationText = track.durationText,
            albumName = track.albumName,
            playedAt = playedAt,
            listenedMs = heard,
            explicit = track.explicit,
            fromAccount = row["from_account"]?.jsonPrimitive?.booleanOrNull ?: false,
            device = row["origin_device"]?.jsonPrimitive?.contentOrNull,
        )
    }
    val library = LibraryDocument(liked = likedRefs, playlists = playlists)
    return buildJsonObject {
        put("app", "Sonora")
        put("version", 1)
        put("settings", AppSettings.exportJson())
        put("history", json.encodeToJsonElement(ListSerializer(PlayRecord.serializer()), historyRecords))
        put("library", json.encodeToJsonElement(LibraryDocument.serializer(), library))
        if (rustChecksumVerified) put("_desktop_checksum_verified", true)
    }
}

private fun parseDurationMs(text: String): Long {
    val parts = text.trim().split(':').mapNotNull { it.trim().toLongOrNull() }
    return when (parts.size) {
        2 -> (parts[0] * 60L + parts[1]) * 1000L
        3 -> (parts[0] * 3600L + parts[1] * 60L + parts[2]) * 1000L
        else -> 0L
    }
}

private fun qualifiedMinutes(records: List<PlayRecord>): Long {
    var totalMs = 0L
    for (r in records) {
        val heard = r.listenedMs.coerceAtLeast(0L)
        val qualified = if (r.fromAccount || r.device != null) {
            true
        } else {
            val dur = r.durationText?.let(::parseDurationMs) ?: 0L
            val threshold = if (dur in 1..59_999L) dur / 2L else 30_000L
            heard >= threshold
        }
        if (qualified) totalMs += heard
    }
    return totalMs / 60_000L
}

/** Validates an Android or Desktop Sonora backup and returns counts for preview before import. */
fun summarizeSonoraBackup(element: JsonElement): BackupPreviewSummary {
    val doc = element as? JsonObject ?: error("Not a Sonora export")
    val json = Json { ignoreUnknownKeys = true }
    val warnings = mutableListOf<String>()
    val source: String
    val version: Int
    val normalized: JsonObject
    val checksumVerified: Boolean
    if (isDesktopBackup(doc)) {
        source = "Desktop"
        version = doc["schema_version"]?.jsonPrimitive?.intOrNull ?: 0
        normalized = normalizeBackupForAndroid(doc)
        checksumVerified = normalized["_desktop_checksum_verified"]?.jsonPrimitive?.booleanOrNull == true
        if (version == 1) {
            warnings += "Legacy desktop v1 backup: play history was not included."
        }
        warnings += "Desktop settings, provider logins, and downloaded files stay local."
    } else {
        source = "Android"
        version = doc["version"]?.jsonPrimitive?.intOrNull ?: 0
        checksumVerified = verifyOptionalChecksum(doc)
        normalized = validateSonoraBackup(doc)
        warnings += "Provider logins and downloaded audio files stay local."
    }
    val history = json.decodeFromJsonElement(ListSerializer(PlayRecord.serializer()), normalized.getValue("history"))
    val library = json.decodeFromJsonElement(LibraryDocument.serializer(), normalized.getValue("library"))
    return BackupPreviewSummary(
        source = source,
        schemaVersion = version,
        likedCount = library.liked.size,
        playlistCount = library.playlists.size,
        historyCount = history.size,
        wrappedMinutes = qualifiedMinutes(history),
        checksumVerified = checksumVerified,
        warnings = warnings,
    )
}
