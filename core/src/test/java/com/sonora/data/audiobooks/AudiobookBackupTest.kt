package com.sonora.data.audiobooks

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class AudiobookBackupTest {
    @Test fun oldBackupsWithoutAudiobooksKeepCurrentProgress() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val prefs = context.getSharedPreferences("audiobooks", Context.MODE_PRIVATE)
        prefs.edit().clear().commit()
        Audiobooks.init(context)
        Audiobooks.save("book:example/chapter.mp3", 25000, "Book", "Author")
        val doc = kotlinx.serialization.json.buildJsonObject {
            put("app", JsonPrimitive("Sonora"))
            put("version", JsonPrimitive(1))
            put("settings", com.sonora.data.settings.AppSettings.exportJson())
            put("history", com.sonora.data.history.History.exportJson())
            put("library", com.sonora.data.library.LibraryStore.exportJson())
        }
        com.sonora.data.backup.restoreSonoraBackup(doc)
        assertEquals(25000L, Audiobooks.resumeAt("book:example/chapter.mp3"))
        prefs.edit().clear().commit()
        Audiobooks.init(context)
    }

    @Test fun progressExportRoundTripsAndInvalidInputPreservesExistingProgress() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val prefs = context.getSharedPreferences("audiobooks", Context.MODE_PRIVATE)
        prefs.edit().clear().commit()
        Audiobooks.init(context)
        Audiobooks.save("book:example/chapter.mp3", 25000, "Book", "Author")
        val original = Audiobooks.exportProgressJson()
        assertThrows(Exception::class.java) { Audiobooks.importProgressJson(JsonPrimitive("bad")) }
        assertEquals(original, Audiobooks.exportProgressJson())
        Audiobooks.importProgressJson(original)
        Audiobooks.init(context)
        assertEquals(25000L, Audiobooks.resumeAt("book:example/chapter.mp3"))
        prefs.edit().clear().commit()
        Audiobooks.init(context)
    }
}
