package com.sonora.data.subsonic

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.sonora.data.account.FakeSealer
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class SubsonicCredentialStoreTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val prefs = context.getSharedPreferences("subsonic-test", Context.MODE_PRIVATE)
    private val server = Subsonic.Server("https://example.test", "alice", "private-token", "private-salt", "navidrome")

    @Test fun legacyCredentialsMigrateOnlyAfterVerifiedSealing() {
        prefs.edit().clear().putString("url", server.url).putString("user", server.user)
            .putString("token", server.token).putString("salt", server.salt).putString("type", server.type).commit()
        val sealer = FakeSealer().apply { unavailable = true }
        val store = SubsonicCredentialStore(prefs, sealer)
        assertEquals(server, store.load())
        assertEquals(server.token, prefs.getString("token", null))
        sealer.unavailable = false
        assertEquals(server, store.load())
        assertFalse(prefs.contains("token"))
        assertFalse(prefs.contains("salt"))
        assertTrue(prefs.all.values.none { it.toString().contains(server.token) })
        assertEquals(server, store.load())
    }

    @Test fun failedSealAndOpenPreservePreviouslySavedCredentials() {
        prefs.edit().clear().commit()
        val sealer = FakeSealer()
        val store = SubsonicCredentialStore(prefs, sealer)
        assertTrue(store.save(server))
        val previous = prefs.getString("server_sealed_v1", null)
        sealer.unavailable = true
        assertFalse(store.save(server.copy(user = "bob")))
        assertNull(store.load())
        assertEquals(previous, prefs.getString("server_sealed_v1", null))
        sealer.unavailable = false
        assertEquals(server, store.load())
    }
}
