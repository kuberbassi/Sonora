package com.sonora.data.settings

import org.junit.Assert.assertEquals
import org.junit.Test

class AutomaticAudioQualityTest {
    @Test fun choosesQualityFromAvailableEstimate() {
        assertEquals(AudioQuality.HIGH, automaticAudioQuality(0))
        assertEquals(AudioQuality.LOW, automaticAudioQuality(199))
        assertEquals(AudioQuality.NORMAL, automaticAudioQuality(200))
        assertEquals(AudioQuality.NORMAL, automaticAudioQuality(399))
        assertEquals(AudioQuality.HIGH, automaticAudioQuality(400))
    }

    @Test fun freshStreamingDefaultsToHigh() {
        assertEquals(AudioQuality.HIGH, PlaybackSettings().wifiQuality)
        assertEquals(AudioQuality.HIGH, PlaybackSettings().mobileQuality)
    }
}
