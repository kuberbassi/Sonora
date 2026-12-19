package com.sonora.data.releases

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.sonora.core.RustCore
import com.sonora.data.model.ArtistPage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class NewReleasesFallbackTest {
    @Test fun followAndUnfollowStillUpdateLocalStateWithoutRust() {
        assertFalse(RustCore.available)
        val context = ApplicationProvider.getApplicationContext<Context>()
        NewReleases.follow(context, "UCfallback", "Artist", null)
        assertEquals("Artist", NewReleases.followed.value.first { it.browseId == "UCfallback" }.name)
        NewReleases.unfollow(context, "UCfallback")
        assertFalse(NewReleases.isFollowed("UCfallback"))

        val page = ArtistPage(songs = emptyList(), moreSongsBrowseId = null, sections = emptyList(), name = "Page artist")
        NewReleases.follow(context, "UCpage", page)
        assertTrue(NewReleases.isFollowed("UCpage"))
        NewReleases.unfollow(context, "UCpage")
    }
}
