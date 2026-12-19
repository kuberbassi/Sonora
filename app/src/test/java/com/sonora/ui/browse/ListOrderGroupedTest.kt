package com.sonora.ui.browse

import com.sonora.data.model.Song
import org.junit.Assert.assertEquals
import org.junit.Test

class ListOrderGroupedTest {
    private val songs = listOf(
        Song("a", "One", "Sela", null, albumId = "MPREb_new", albumName = "Glasshouse"),
        Song("b", "Two", "June Arden", null, albumId = "MPREb_old", albumName = "Northern Line"),
        Song("c", "Three", "Sela", null, albumId = "MPREb_mid", albumName = "Afterlight"),
        Song("d", "Four", "", null),
        Song("e", "Five", "June Arden", null, albumId = "MPREb_old", albumName = "Northern Line"),
    )
    private val years = mapOf("MPREb_new" to 2024, "MPREb_mid" to 2019, "MPREb_old" to 2011)

    private fun ids(order: ListOrder, y: Map<String, Int> = years) = order.grouped(songs, y) { it }.joinToString("") { it.videoId }

    @Test fun byArtistThenAlbum() = assertEquals("becad", ids(ListOrder.ARTIST))

    @Test fun byAlbumKeepingListOrderInside() = assertEquals("cabed", ids(ListOrder.ALBUM))

    @Test fun newestReleaseFirstUnknownLast() = assertEquals("acbed", ids(ListOrder.RELEASE))

    @Test fun yearsNotKnownYetKeepTheListOrder() = assertEquals("cabed", ids(ListOrder.RELEASE, emptyMap()))

    @Test fun otherOrdersAreLeftAlone() = assertEquals("abcde", ids(ListOrder.A_TO_Z))
    @Test fun togglingKeepsTheSelectedSortCriterion() {
        ListOrder.entries.filterNot { it.reversed }.forEach { order ->
            assertEquals(order, order.toggle().base)
            assertEquals(order, order.toggle().toggle())
        }
    }

    @Test fun reverseDefaultPreservesTheUnderlyingList() = assertEquals("edcba", ids(ListOrder.DEFAULT_REVERSED))

    @Test fun reversedGroupsKeepUnknownAtTheEnd() {
        assertEquals("acbed", ids(ListOrder.ARTIST_REVERSED))
        assertEquals("beacd", ids(ListOrder.ALBUM_REVERSED))
        assertEquals("becad", ids(ListOrder.RELEASE_REVERSED))
    }
}
