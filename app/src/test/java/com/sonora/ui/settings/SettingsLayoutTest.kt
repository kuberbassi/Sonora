package com.sonora.ui.settings

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SettingsLayoutTest {
    @Test fun soundSettingsExposeOnlyListeningChoices() {
        val audio = SETTINGS_CATEGORIES.single { it.key == "audio" }
        val names = audio.groups.flatMap { it.second }.toSet()
        assertTrue(names.containsAll(listOf("On Wi-Fi", "On mobile data", "Loudness normalization", "Audio sources", "Equalizer")))
        assertTrue(names.intersect(setOf("Bit-perfect output", "Output precision", "Prefer USB DAC", "Spatial audio", "Volume level")).isEmpty())
    }
    /** A page left off the main list can only be reached by searching. */
    @Test fun everyPageIsOnTheMainList() {
        val listed = SETTINGS_HOME.flatMap { it.second }
        assertEquals(SETTINGS_CATEGORIES.map { it.key }.sorted(), listed.sorted())
    }

    @Test fun frequentlyUsedPlaybackOptionsStayVisible() {
        val playback = SETTINGS_CATEGORIES.single { it.key == "playback" }
        val groups = playback.groups.toMap()
        for (name in listOf("Loading ahead", "Autoplay and suggestions", "Headphones and background")) {
            val titles = groups.getValue(name)
            val visible = FOLDED_GROUPS.getValue(name)
            assertTrue("$name keeps main options visible", visible > 0 && visible < titles.size)
        }
        assertEquals("Autoplay", groups.getValue("Autoplay and suggestions").first())
    }

    /** Every setting on the Settings screen has a page and a group; none falls into a "More" pile. */
    @Test fun everySettingHasItsPlace() {
        val dir = listOf("src/main/java", "app/src/main/java").map { File(it, "com/sonora/ui/settings") }.first { it.isDirectory }
        val source = dir.listFiles { f -> f.isFile && f.extension == "kt" }!!.joinToString("\n") { it.readText() }
        val rows = Regex("""\bEntry\(\s*"([^"]+)"""").findAll(source).map { it.groupValues[1] }.toSet()
        val named = SETTINGS_CATEGORIES.flatMap { c -> c.groups.flatMap { it.second } }
        assertEquals("named twice", named.groupBy { it }.filter { it.value.size > 1 }.keys, emptySet<String>())
        assertEquals("settings with no place", rows - named.toSet(), emptySet<String>())
        assertEquals("places with no setting", named.toSet() - rows, emptySet<String>())
        assertTrue(rows.size > 100)
    }
}
