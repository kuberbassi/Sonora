package com.sonora.ui.player

import com.sonora.data.NerdStats
import com.sonora.playback.AudioFormatInfo
import org.junit.Assert.*
import org.junit.Test

class SourceQualityBadgeTest {
    @Test fun unknownQualityNeverClaimsLossless() {
        assertEquals("Resolving audio…", sourceQualityLabel(null, null))
        assertEquals("InnerTube · quality pending", sourceQualityLabel(NerdStats.Source("InnerTube"), null))
    }
    @Test fun showsRealLosslessPrecisionAndLossyBitrate() {
        assertEquals("Qobuz · FLAC · 24-bit · 96 kHz", sourceQualityLabel(NerdStats.Source("Qobuz",24,96000), AudioFormatInfo("FLAC",null,96000,2,24)))
        assertEquals("JioSaavn · AAC · 320 kbps", sourceQualityLabel(NerdStats.Source("JioSaavn",kbps=320), AudioFormatInfo("AAC",null,44100,2)))
    }

    @Test fun decoderWinsOverProviderClaims() {
        val advertised = NerdStats.Source("Add-on", 24, 192000)
        assertEquals("Add-on · quality pending", sourceQualityLabel(advertised, null))
        assertEquals("Add-on · FLAC · 16-bit · 44.1 kHz", sourceQualityLabel(advertised, AudioFormatInfo("FLAC", null, 44100, 2, 16)))
        assertFalse(isHighestQuality(advertised, AudioFormatInfo("AAC", 256, 44100, 2)))
    }
    @Test fun onlyLosslessCountsAsTheHighestQuality() {
        org.junit.Assert.assertFalse(isHighestQuality(NerdStats.Source("Qobuz", 24, 96000), null))
        org.junit.Assert.assertTrue(isHighestQuality(NerdStats.Source("Tidal"), com.sonora.playback.AudioFormatInfo("FLAC", null, 44100, 2, 16)))
        org.junit.Assert.assertFalse(isHighestQuality(NerdStats.Source("YouTube · InnerTube", kbps = 256), com.sonora.playback.AudioFormatInfo("AAC", 256, 44100, 2)))
        org.junit.Assert.assertFalse(isHighestQuality(NerdStats.Source("Checking highest quality"), null))
        org.junit.Assert.assertFalse(isHighestQuality(null, null))
    }

    @Test fun qualityTextUsesCanonicalDesktopAlignedTiers() {
        val source = NerdStats.Source("Community source",24,192000,320)
        assertEquals("HQ", qualityStatusLabel(source, AudioFormatInfo("AAC",320,44100,2), true))
        assertEquals("Lossless", qualityStatusLabel(source, AudioFormatInfo("FLAC",null,44100,2,16), false))
        assertEquals("Hi-Res Lossless", qualityStatusLabel(source, AudioFormatInfo("FLAC",null,96000,2,24), false))
        // Dolby audio is named as Dolby, with its channels.
        assertEquals("Dolby Atmos · 7.1", qualityStatusLabel(source, AudioFormatInfo("E-AC-3", 768, 48000, 8, mime = "audio/eac3-joc"), false))
        assertEquals("Dolby Atmos", qualityStatusLabel(source, AudioFormatInfo("AC-4", null, 48000, 2, mime = "audio/ac4"), false))
        assertEquals("Dolby Digital Plus · 5.1", qualityStatusLabel(source, AudioFormatInfo("E-AC-3", 640, 48000, 6, mime = "audio/eac3"), false))
        assertEquals("Upgrading", qualityStatusLabel(null, null, true))
        assertEquals("Audio", qualityStatusLabel(null, null, false))
    }

    @Test fun jioSaavnAndYouTubeUseHonestTierLabels() {
        assertEquals("HQ", qualityStatusLabel(NerdStats.Source("JioSaavn", kbps = 320), AudioFormatInfo("MP4A.40.2", 330, 44100, 2), false))
        assertEquals("Standard", qualityStatusLabel(NerdStats.Source("YouTube · InnerTube", kbps = 165), AudioFormatInfo("OPUS", 165, 48000, 2), false))
        assertEquals("Standard", qualityStatusLabel(NerdStats.Source("YouTube · InnerTube", kbps = 160), AudioFormatInfo("OPUS", null, 48000, 2), false))
        assertEquals("Standard", qualityStatusLabel(NerdStats.Source("YouTube · InnerTube"), AudioFormatInfo("OPUS", 165, 48000, 2), true))
        assertEquals("Standard", qualityStatusLabel(NerdStats.Source("YouTube · InnerTube", kbps = 48), AudioFormatInfo("OPUS", 48, 48000, 2), false))
        assertEquals("Lossless", qualityStatusLabel(NerdStats.Source("Lossless Bridge"), AudioFormatInfo("FLAC", null, 44100, 2, 16), false))
    }
}
