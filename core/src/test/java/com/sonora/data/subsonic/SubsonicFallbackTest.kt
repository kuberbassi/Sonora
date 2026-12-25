package com.sonora.data.subsonic

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.sonora.core.RustCore
import com.sonora.data.account.FakeSealer
import java.net.ServerSocket
import kotlin.concurrent.thread
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class SubsonicFallbackTest {
    @Test fun savedServerStreamUrlAndDisconnectSyncThroughRustCore() {
        assertTrue(RustCore.available)
        val context = ApplicationProvider.getApplicationContext<Context>()
        context.getSharedPreferences("subsonic", Context.MODE_PRIVATE).edit()
            .putString("url", "https://music.example")
            .putString("user", "alice")
            .putString("token", "token")
            .putString("salt", "salt")
            .commit()
        Subsonic.init(context, FakeSealer())
        assertEquals("alice", Subsonic.server.value?.user)
        assertTrue(Subsonic.streamUrl("subsonic:42")!!.startsWith("https://music.example/rest/stream"))
        assertTrue(Subsonic.resolveCover("subsonic://cover/al-9")!!.startsWith("https://music.example/rest/getCoverArt"))
        Subsonic.disconnect()
        assertNull(Subsonic.server.value)
        assertNull(Subsonic.streamUrl("subsonic:42"))
        assertFalse(context.getSharedPreferences("subsonic", Context.MODE_PRIVATE).contains("url"))
    }

    @Test fun connectsAndMirrorsSessionToRustCore() = runBlocking {
        assertTrue(RustCore.available)
        val context = ApplicationProvider.getApplicationContext<Context>()
        Subsonic.init(context, FakeSealer())
        val server = ServerSocket(0).apply { soTimeout = 5000 }
        val worker = thread {
            server.accept().use { socket ->
                val input = socket.getInputStream().bufferedReader()
                while (!input.readLine().isNullOrEmpty()) { }
                val body = """{"subsonic-response":{"status":"ok","version":"1.16.1","type":"navidrome"}}"""
                socket.getOutputStream().write("HTTP/1.1 200 OK\r\nContent-Length: ${body.length}\r\nConnection: close\r\n\r\n$body".toByteArray())
            }
        }
        try {
            val result = Subsonic.connect("http://127.0.0.1:${server.localPort}", "alice", "password").getOrThrow()
            assertEquals("alice", result.user)
            assertEquals("navidrome", Subsonic.server.value?.type)
        } finally {
            server.close()
            worker.join()
            Subsonic.disconnect()
        }
    }
}
