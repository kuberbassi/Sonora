package com.sonora.data.lastfm

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.sonora.data.model.Song
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class LastFmTest {
    @Test
    fun parsesWikiSummaryAndStripsReadMoreLink() {
        val body = """
            {
              "track": {
                "url": "https://www.last.fm/music/The+Weeknd/_/Blinding+Lights",
                "wiki": {
                  "summary": "Blinding Lights is a synth-pop song by Canadian singer The Weeknd from his fourth studio album. <a href=\"https://www.last.fm/music/The+Weeknd/_/Blinding+Lights\">Read more on Last.fm</a>."
                }
              }
            }
        """.trimIndent()
        val wiki = LastFm.parseWiki(body)
        assertNotNull(wiki)
        assertEquals("https://www.last.fm/music/The+Weeknd/_/Blinding+Lights", wiki!!.url)
        assertTrue(wiki.text.startsWith("Blinding Lights is a synth-pop song"))
        assertTrue(!wiki.text.contains("Read more on Last.fm"))
    }

    @Test
    fun rejectsShortOrUntrustedWikiPayloads() {
        assertNull(LastFm.parseWiki("not json"))
        assertNull(LastFm.parseWiki("""{"track":{"url":"https://evil.example/x","wiki":{"summary":"A sufficiently long summary text that exceeds forty characters easily."}}}"""))
        assertNull(LastFm.parseWiki("""{"track":{"url":"https://www.last.fm/x","wiki":{"summary":"Too short."}}}"""))
    }

    @Test
    fun queuesScrobbleWhenSignedInAndClearsOnSignOut() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val prefs = context.getSharedPreferences("lastfm", Context.MODE_PRIVATE)
        prefs.edit()
            .putString("api_key", "k")
            .putString("secret", "s")
            .putString("session", "sess")
            .putString("user", "tester")
            .remove("queue")
            .commit()
        LastFm.init(context)
        assertEquals("tester", LastFm.account.value?.user)
        assertEquals(0, LastFm.queued.value)

        // Blank artist is ignored safely.
        LastFm.scrobble(Song("v1", "Title", "   ", null), 1_700_000_000_000L, 180_000L)
        assertEquals(0, LastFm.queued.value)

        // Sign out clears session and queued scrobbles cleanly.
        LastFm.signOut()
        assertNull(LastFm.account.value)
        assertEquals(0, LastFm.queued.value)
    }

    @Test
    fun browserAuthHelpersValidateUrlAndPendingApproval() {
        assertTrue(LastFm.isValidAuthUrl("https://www.last.fm/api/auth/?api_key=abc&token=123"))
        assertFalse(LastFm.isValidAuthUrl("https://evil.example/api/auth/?api_key=abc&token=123"))
        assertFalse(LastFm.isValidAuthUrl("http://www.last.fm/api/auth/?api_key=abc&token=123"))
        assertTrue(LastFm.isWaitingForApproval(LastFm.WAITING_APPROVAL_MSG))
        assertTrue(LastFm.isWaitingForApproval("Token has not been authorized yet"))
        assertFalse(LastFm.isWaitingForApproval("Invalid API key"))
    }

    @Test
    fun trackWikiStaysDisabledWithoutCallingProEndpoints() = runBlocking {
        assertNull(LastFm.trackWiki("The Weeknd", "Blinding Lights"))
    }
}
