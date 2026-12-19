package com.sonora.data.account

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.sonora.data.innertube.Innertube
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class AccountStoreTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val prefs = context.getSharedPreferences("account", Context.MODE_PRIVATE)
    private val sealer = FakeSealer()
    private val cookieA = "SAPISID=aaa/111; __Secure-3PAPISID=aaa/111; SID=sid-a"
    private val cookieB = "SAPISID=bbb/222; __Secure-1PAPISID=bbb/222; SID=sid-b"

    @Before fun setUp() { prefs.edit().clear().commit() }

    @After fun tearDown() {
        while (AccountStore.signedIn.value) AccountStore.signOut()
        prefs.edit().clear().commit()
    }

    /** Nothing in the stored preferences reads as a credential. */
    private fun assertNothingReadable() {
        for ((key, value) in prefs.all) for (secret in listOf("SAPISID", "aaa/111", "bbb/222", "sid-a", "sid-b", "shiv@example.com"))
            assertFalse("$key holds $secret", value.toString().contains(secret))
    }

    private val plaintextKeys = listOf("accounts_v2", "cookie", "profile_name", "profile_email", "profile_photo")

    @Test
    fun savedProfileShowsAsSoonAsTheAppStarts() {
        // What a signed-in run of a single-account version leaves behind; the next start may have no network yet.
        prefs.edit().putString("cookie", "SAPISID=abc; HSID=def")
            .putString("profile_name", "Shiv").putString("profile_email", "shiv@example.com")
            .putString("profile_photo", "https://example.com/me.jpg").commit()
        AccountStore.init(context, sealer)
        assertTrue(AccountStore.signedIn.value)
        assertEquals("Shiv", AccountStore.account.value?.name)
        assertEquals("shiv@example.com", AccountStore.account.value?.email)
        assertEquals("SAPISID=abc; HSID=def", Innertube.cookie)
        assertTrue(plaintextKeys.none { prefs.contains(it) })
        assertNothingReadable()
    }

    @Test
    fun signingOutForgetsTheSavedProfile() {
        prefs.edit().putString("cookie", "SAPISID=abc").putString("profile_name", "Shiv").commit()
        AccountStore.init(context, sealer)
        AccountStore.signOut()
        assertNull(AccountStore.account.value)
        assertNull(prefs.getString("profile_name", null))
        assertNull(prefs.getString("accounts_sealed_v1", null))
    }

    @Test
    fun theReadableListOfAnEarlierVersionIsSealedThenRemovedAndReadsBackAfterARestart() {
        val list = """[{"id":"a","cookie":"$cookieA","name":"Asha","email":"asha@example.com","dataSyncId":"sync-a"},""" +
            """{"id":"b","cookie":"$cookieB","name":"Bo","email":"bo@example.com"}]"""
        prefs.edit().putString("accounts_v2", list).putString("active_id", "b").commit()
        AccountStore.init(context, sealer)
        assertTrue(AccountStore.signedIn.value)
        assertEquals(cookieB, Innertube.cookie)
        assertEquals(listOf("a", "b"), AccountStore.accounts.value.map { it.id })
        assertNull(prefs.getString("accounts_v2", null))
        assertNotNull(prefs.getString("accounts_sealed_v1", null))
        assertNothingReadable()

        // A restart reads the sealed copy, with its key.
        AccountStore.init(context, sealer)
        assertTrue(AccountStore.signedIn.value)
        assertEquals(cookieB, Innertube.cookie)
        assertEquals(listOf("Asha", "Bo"), AccountStore.accounts.value.map { it.name })
        assertEquals("b", AccountStore.accounts.value.single { it.active }.id)
        AccountStore.switchTo("a")
        assertEquals(cookieA, Innertube.cookie)
    }

    @Test
    fun aReadableCopyLeftByAnInterruptedUpdateGoesOnceTheSealedOneOpens() {
        AccountStore.init(context, sealer)
        AccountStore.signIn(cookieA)
        prefs.edit().putString("accounts_v2", """[{"id":"x","cookie":"$cookieB"}]""").commit()
        AccountStore.init(context, sealer)
        assertEquals(cookieA, Innertube.cookie)
        assertFalse(prefs.contains("accounts_v2"))
        assertNothingReadable()
    }

    @Test
    fun transientKeystoreFailurePreservesSealedAccountForRecovery() {
        AccountStore.init(context, sealer)
        AccountStore.signIn(cookieA)
        val stored = prefs.getString("accounts_sealed_v1", null)
        sealer.unavailable = true
        AccountStore.init(context, sealer)
        assertFalse(AccountStore.signedIn.value)
        assertEquals(stored, prefs.getString("accounts_sealed_v1", null))
        assertEquals(0, sealer.forgotten)
        sealer.unavailable = false
        AccountStore.init(context, sealer)
        assertTrue(AccountStore.signedIn.value)
        assertEquals(cookieA, Innertube.cookie)
    }

    @Test
    fun failedMigrationPreservesExistingAccountUntilSealingSucceeds() {
        val legacy = """[{"id":"a","cookie":"$cookieA","name":"Asha"}]"""
        prefs.edit().putString("accounts_v2", legacy).commit()
        sealer.unavailable = true
        AccountStore.init(context, sealer)
        assertEquals(cookieA, Innertube.cookie)
        assertEquals(legacy, prefs.getString("accounts_v2", null))
        sealer.unavailable = false
        AccountStore.init(context, sealer)
        assertEquals(cookieA, Innertube.cookie)
        assertFalse(prefs.contains("accounts_v2"))
        assertNothingReadable()
    }

    @Test
    fun failedAccountUpdateKeepsLastVerifiedSealedCopy() {
        AccountStore.init(context, sealer)
        AccountStore.signIn(cookieA)
        val stored = prefs.getString("accounts_sealed_v1", null)
        sealer.unavailable = true
        AccountStore.signIn(cookieB)
        assertEquals(stored, prefs.getString("accounts_sealed_v1", null))
        sealer.unavailable = false
        AccountStore.init(context, sealer)
        assertEquals(cookieA, Innertube.cookie)
    }

    @Test
    fun severalAccountsAreKeptSealedAndSwitchedBetween() {
        AccountStore.init(context, sealer)
        AccountStore.signIn(cookieA)
        val a = AccountStore.accounts.value.single().id
        AccountStore.signIn(cookieB)
        val b = AccountStore.accounts.value.single { it.active }.id
        assertEquals(2, AccountStore.accounts.value.size)
        AccountStore.switchTo(a)
        assertEquals(cookieA, Innertube.cookie)
        assertNothingReadable()

        AccountStore.init(context, sealer)
        assertEquals(listOf(a, b), AccountStore.accounts.value.map { it.id })
        assertEquals(a, AccountStore.accounts.value.single { it.active }.id)
        assertEquals(cookieA, Innertube.cookie)
        AccountStore.remove(b)
        AccountStore.init(context, sealer)
        assertEquals(listOf(a), AccountStore.accounts.value.map { it.id })
        AccountStore.signOut()
        AccountStore.init(context, sealer)
        assertFalse(AccountStore.signedIn.value)
        assertFalse(prefs.contains("accounts_sealed_v1"))
    }
}
