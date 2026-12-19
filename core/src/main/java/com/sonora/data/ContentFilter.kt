package com.sonora.data

import com.sonora.data.model.ArtistPage
import com.sonora.data.model.HomeShelf
import com.sonora.data.model.SearchResult
import com.sonora.data.model.Song
import com.sonora.data.settings.AppSettings

/**
 * "Hide explicit content": songs, albums and cards YouTube Music badges "E"
 * are left out of Home, search, album and artist pages, and out of what
 * autoplay and radio queue. Only what's marked is caught, so a track the
 * catalogue doesn't label still shows.
 */
object ContentFilter {
    val hideExplicit: Boolean get() = AppSettings.library.value.hideExplicit

    fun songs(list: List<Song>, hide: Boolean = hideExplicit): List<Song> =
        if (hide) list.filterNot { it.isExplicit == true } else list

    fun shelves(list: List<HomeShelf>, hide: Boolean = hideExplicit): List<HomeShelf> =
        list.map { s ->
            s.copy(items = s.items.filterNot {
                (hide && it.explicit) || (it.videoId != null && DiscoveryFilter.hide(it.title, it.subtitle, it.video || s.videos))
            })
        }.filter { it.items.isNotEmpty() }

    fun results(list: List<SearchResult>, hide: Boolean = hideExplicit): List<SearchResult> =
        list.filterNot {
            when (it) {
                is SearchResult.Track -> (hide && it.song.isExplicit == true) || DiscoveryFilter.hide(it.song.title, it.song.artist, it.song.isVideo)
                is SearchResult.TopTrack -> (hide && it.song.isExplicit == true) || DiscoveryFilter.hide(it.song.title, it.song.artist, it.song.isVideo)
                is SearchResult.Browse -> hide && it.item.explicit
            }
        }

    fun artist(page: ArtistPage, hide: Boolean = hideExplicit): ArtistPage =
        page.copy(songs = songs(page.songs, hide), sections = shelves(page.sections, hide))
}
