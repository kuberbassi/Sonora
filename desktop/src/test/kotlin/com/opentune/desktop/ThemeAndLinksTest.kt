package com.opentune.desktop

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.opentune.data.model.Song
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ThemeAndLinksTest {
    @Test fun pureBlackSchemeUsesTrueBlackBackgroundAndSteppedContainers() {
        val black = studioScheme(dark = true, seed = Color(0xFF2196F3), pureBlack = true)
        val grey = studioScheme(dark = true, seed = Color(0xFF2196F3), pureBlack = false)

        assertEquals(Color.Black, black.background)
        assertEquals(Color.Black, black.surface)
        assertEquals(Color.Black, black.surfaceContainerLowest)
        assertTrue("Non-pureBlack studio dark background should remain dark grey", grey.background.luminance() > 0.005f)
        assertTrue(black.surfaceContainerLow.luminance() > black.surfaceContainerLowest.luminance())
        assertTrue(black.surfaceContainer.luminance() > black.surfaceContainerLow.luminance())
        assertTrue(black.surfaceContainerHigh.luminance() > black.surfaceContainer.luminance())
        assertTrue(black.surfaceContainerHighest.luminance() > black.surfaceContainerHigh.luminance())
    }

    @Test fun splitArtistsHandlesSingleMultipleAndMixedDelimiters() {
        assertEquals(emptyList<String>(), splitArtists("   "))
        assertEquals(listOf("Pritam"), splitArtists("Pritam"))
        assertEquals(listOf("Unknown Brain", "Chris Linton"), splitArtists("Unknown Brain, Chris Linton"))
        assertEquals(listOf("Pritam", "Arijit Singh", "Nikhita Gandhi"), splitArtists("Pritam, Arijit Singh & Nikhita Gandhi"))
        assertEquals(listOf("Arijit Singh", "Shreya Ghoshal"), splitArtists("Arijit Singh, Arijit Singh & Shreya Ghoshal"))

        val segments = splitArtistSegments("Unknown Brain, Chris Linton & K-391")
        assertEquals(
            listOf(
                ArtistSegment("Unknown Brain", ", "),
                ArtistSegment("Chris Linton", " & "),
                ArtistSegment("K-391", ""),
            ),
            segments,
        )
    }

    @Test fun interpolatedPositionFreezesWhenPausedAndClampsWhenPlaying() {
        assertEquals(42_500L, interpolatedPositionMs(anchorMs = 42_500L, elapsedNs = 300_000_000L, durationMs = 180_000L, playing = false))
        assertEquals(42_500L, interpolatedPositionMs(anchorMs = 42_500L, elapsedNs = -5_000_000L, durationMs = 180_000L, playing = true))
        assertEquals(42_800L, interpolatedPositionMs(anchorMs = 42_500L, elapsedNs = 300_000_000L, durationMs = 180_000L, playing = true))
        assertEquals(180_000L, interpolatedPositionMs(anchorMs = 179_900L, elapsedNs = 500_000_000L, durationMs = 180_000L, playing = true))
        assertEquals(10_500L, interpolatedPositionMs(anchorMs = 10_000L, elapsedNs = 500_000_000L, durationMs = 0L, playing = true))
    }

    @Test fun clickingArtistLinkInsideClickableRowInvokesArtistAndNotRow() {
        var rowClicks = 0
        var artistClicks = mutableListOf<String>()
        var artistBounds = androidx.compose.ui.geometry.Rect.Zero
        val song = Song(
            videoId = "abc12345678",
            title = "Superhero",
            artist = "Unknown Brain, Chris Linton",
            thumbnailUrl = null,
        )
        val scene = ImageComposeScene(600, 120, Density(1f)) {
            MaterialTheme(colorScheme = studioScheme(dark = true)) {
                Box(Modifier.fillMaxSize()) {
                    Row(
                        Modifier.fillMaxWidth().height(72.dp).clickable { rowClicks++ }.padding(12.dp),
                    ) {
                        Column {
                            ArtistLinks(
                                song = song,
                                style = TextStyle(fontSize = 14.sp),
                                color = Color.White,
                                onArtistClick = { _, who -> artistClicks += who },
                                modifier = Modifier.onGloballyPositioned { artistBounds = it.boundsInRoot() },
                            )
                        }
                    }
                }
            }
        }
        try {
            scene.render(0L)
            assertTrue("Expected non-empty artist text bounds", artistBounds.width > 20f && artistBounds.height > 5f)
            val clickAt = Offset(artistBounds.left + 12f, artistBounds.center.y)
            scene.sendPointerEvent(PointerEventType.Move, clickAt, timeMillis = 10L)
            scene.sendPointerEvent(PointerEventType.Press, clickAt, timeMillis = 20L, button = PointerButton.Primary)
            scene.sendPointerEvent(PointerEventType.Release, clickAt, timeMillis = 30L, button = PointerButton.Primary)
            scene.render(50_000_000L)

            assertEquals(listOf("Unknown Brain"), artistClicks)
            assertEquals(0, rowClicks)
        } finally {
            scene.close()
        }
    }
}
