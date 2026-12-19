package com.sonora.data

import com.sonora.data.model.BrowseItem
import com.sonora.data.model.BrowseType
import com.sonora.data.model.HomeShelf
import com.sonora.data.model.SearchResult
import com.sonora.data.model.ShelfItem
import com.sonora.data.model.Song
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ContentFilterTest {
    @Test fun discoveryFilterTargetsSpecificAdultAndNonMusicVideoSignals() {
        assertTrue(DiscoveryFilter.hide("Desi sex video", "Unknown", true))
        assertTrue(DiscoveryFilter.hide("XNXX clip", "Unknown", true))
        assertTrue(DiscoveryFilter.hide("Action film full movie", "Channel", true))
        assertFalse(DiscoveryFilter.hide("Action film full movie", "Artist", false))
        assertFalse(DiscoveryFilter.hide("Haryanvi Song Official Video", "Artist", true))
        assertFalse(DiscoveryFilter.hide("Bhojpuri Music Video", "Artist", true))
        assertFalse(DiscoveryFilter.hide("Sex on Fire", "Kings of Leon", true))
        assertFalse(DiscoveryFilter.hide("SexyBack", "Justin Timberlake", true))
        assertFalse(DiscoveryFilter.hide("XXX.", "Kendrick Lamar", true))
        assertFalse(DiscoveryFilter.hide("XXX movie song", "Music artist", true))
        assertFalse(DiscoveryFilter.hide("Popular hit full movie song", "Music artist", true))
        assertTrue(DiscoveryFilter.hide("Popular hit full movie", "Film channel", true))
        assertTrue(DiscoveryFilter.hide("Porn video full movie song", "Unknown", true))
    }

    @Test fun hidesFlaggedDiscoveryRowsEvenWhenExplicitLyricsAreAllowed() {
        val bad = Song("bad00000001", "Porn video", "Unknown", null, isVideo = true)
        val music = Song("music000001", "Haryanvi Official Video", "Artist", null, isVideo = true, isExplicit = true)
        assertEquals(listOf(SearchResult.Track(music)), ContentFilter.results(listOf(SearchResult.Track(bad), SearchResult.Track(music)), hide = false))
        val shelf = HomeShelf("Videos", listOf(
            ShelfItem("Porn video", "Unknown", null, "bad00000001", null),
            ShelfItem("Haryanvi Official Video", "Artist", null, "music000001", null),
        ), videos = true)
        assertEquals(listOf("Haryanvi Official Video"), ContentFilter.shelves(listOf(shelf), hide = false).single().items.map { it.title })
    }
    private val clean = Song("clean000001", "Clean", "A", null, isExplicit = false)
    private val unknown = Song("unknown0001", "Unknown", "A", null)
    private val explicit = Song("explicit001", "Explicit", "A", null, isExplicit = true)

    @Test fun hidesOnlyMarkedSongs() {
        assertEquals(listOf(clean, unknown), ContentFilter.songs(listOf(clean, explicit, unknown), hide = true))
        assertEquals(3, ContentFilter.songs(listOf(clean, explicit, unknown), hide = false).size)
    }

    @Test fun dropsShelvesLeftEmpty() {
        val e = ShelfItem("E", "", null, "explicit001", null, explicit = true)
        val c = ShelfItem("C", "", null, "clean000001", null)
        val shelves = listOf(HomeShelf("Mixed", listOf(e, c)), HomeShelf("All explicit", listOf(e)))
        val out = ContentFilter.shelves(shelves, hide = true)
        assertEquals(listOf("Mixed"), out.map { it.title })
        assertEquals(listOf(c), out.single().items)
    }

    @Test fun filtersSearchRowsOfEveryKind() {
        val rows = listOf(
            SearchResult.TopTrack(explicit),
            SearchResult.Track(clean),
            SearchResult.Browse(BrowseItem("MPREb_x", "Album", "", null, BrowseType.ALBUM, explicit = true)),
            SearchResult.Browse(BrowseItem("UCx", "Artist", "", null, BrowseType.ARTIST)),
        )
        assertEquals(2, ContentFilter.results(rows, hide = true).size)
    }
}
