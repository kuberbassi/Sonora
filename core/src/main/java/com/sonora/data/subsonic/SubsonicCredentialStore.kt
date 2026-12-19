package com.sonora.data.subsonic

import android.content.SharedPreferences
import com.sonora.data.SecretSealer
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/** Preserves an existing server until a sealed replacement has been verified. */
internal class SubsonicCredentialStore(
    private val prefs: SharedPreferences,
    private val sealer: SecretSealer,
) {
    @Serializable
    private data class SavedServer(val url: String, val user: String, val token: String, val salt: String, val type: String? = null)

    private val json = Json { ignoreUnknownKeys = true }

    fun load(): Subsonic.Server? {
        val sealed = prefs.getString(SEALED, null)
        if (sealed != null) return runCatching {
            val saved = json.decodeFromString<SavedServer>(sealer.open(sealed))
            removeLegacy()
            Subsonic.Server(saved.url, saved.user, saved.token, saved.salt, saved.type)
        }.getOrNull()
        val url = prefs.getString("url", null) ?: return null
        val user = prefs.getString("user", null) ?: return null
        val token = prefs.getString("token", null) ?: return null
        val salt = prefs.getString("salt", null) ?: return null
        val legacy = Subsonic.Server(url, user, token, salt, prefs.getString("type", null))
        save(legacy)
        return legacy
    }

    fun save(server: Subsonic.Server): Boolean {
        val previous = prefs.getString(SEALED, null)
        return try {
            val text = json.encodeToString(SavedServer(server.url, server.user, server.token, server.salt, server.type))
            val sealed = sealer.seal(text)
            check(sealer.open(sealed) == text) { "sealed server did not verify" }
            check(prefs.edit().putString(SEALED, sealed).commit()) { "sealed server was not saved" }
            removeLegacy()
            true
        } catch (_: Exception) {
            if (prefs.getString(SEALED, null) != previous) {
                val edit = prefs.edit()
                if (previous == null) edit.remove(SEALED) else edit.putString(SEALED, previous)
                edit.commit()
            }
            false
        }
    }

    private fun removeLegacy() {
        prefs.edit().remove("url").remove("user").remove("token").remove("salt").remove("type").commit()
    }

    private companion object { const val SEALED = "server_sealed_v1" }
}
