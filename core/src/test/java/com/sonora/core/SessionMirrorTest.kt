package com.sonora.core

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SessionMirrorTest {
    @Test fun failedSessionUpdatesBlockSensitiveReadsUntilRecovery() {
        var succeed = false
        val mirror = SessionMirror { _, _ -> succeed }
        for (action in listOf("search_all", "browse", "resolve_stream", "fetch_home_recommendations", "browse_podcast_show", "open_comment_thread", "fetch_comment_page", "check_followed_releases")) {
            assertFalse("$action should wait for its session", mirror.allows(action))
        }
        mirror.update("set_ytm_session_cookie", "payload")
        assertFalse(mirror.allows("open_comment_thread"))
        assertTrue(mirror.allows("evaluate_queue_preload"))
        succeed = true
        mirror.update("set_ytm_session_cookie", "payload")
        assertTrue(mirror.allows("open_comment_thread"))
        assertFalse(mirror.allows("subsonic_status"))
        mirror.update("sync_subsonic_session_config", "payload")
        assertTrue(mirror.allows("subsonic_status"))
        succeed = false
        mirror.update("sync_subsonic_session_config", "payload")
        assertFalse(mirror.allows("subsonic_status"))
        assertTrue(mirror.allows("open_comment_thread"))
    }

    @Test fun resetBlocksReadsUntilSessionsAreReinitialized() {
        val mirror = SessionMirror { _, _ -> true }
        mirror.update("set_ytm_session_cookie", "payload")
        mirror.update("sync_subsonic_session_config", "payload")
        mirror.reset()
        assertFalse(mirror.allows("open_comment_thread"))
        assertFalse(mirror.allows("subsonic_status"))
        assertTrue(mirror.allows("evaluate_queue_preload"))
    }

    @Test fun updateDoesNotReturnUntilTheRustUpdateCompletes() {
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        val done = CountDownLatch(1)
        val mirror = SessionMirror { _, _ -> entered.countDown(); release.await(5, TimeUnit.SECONDS) }
        val worker = thread {
            mirror.update("session", "payload")
            done.countDown()
        }
        try {
            assertTrue(entered.await(5, TimeUnit.SECONDS))
            assertFalse(done.await(100, TimeUnit.MILLISECONDS))
            release.countDown()
            assertTrue(done.await(5, TimeUnit.SECONDS))
            assertEquals(0L, done.count)
        } finally {
            release.countDown()
            worker.join(5000)
        }
    }
}
