package com.sonora.playback

import com.sonora.data.settings.VolumeLevel
import org.junit.Assert.assertEquals
import org.junit.Test

class LoudnessGainTest {
    @Test fun normalBringsSongsToTheReference() {
        // A loud modern master, 7 dB over YouTube's reference, comes down 7 dB.
        assertEquals(-7.0, loudnessGainDb(7.0, VolumeLevel.NORMAL, speakerHold = false), 1e-9)
        // Loudness alone cannot establish peak headroom, so never boost a quiet master.
        assertEquals(0.0, loudnessGainDb(-6.0, VolumeLevel.NORMAL, speakerHold = false), 1e-9)
    }

    @Test fun loudSitsFiveDecibelsHigher() {
        assertEquals(-2.0, loudnessGainDb(7.0, VolumeLevel.LOUD, speakerHold = false), 1e-9)
        assertEquals(0.0, loudnessGainDb(0.0, VolumeLevel.LOUD, speakerHold = false), 1e-9)
        assertEquals(0.0, loudnessGainDb(-12.0, VolumeLevel.LOUD, speakerHold = false), 1e-9)
    }

    @Test fun quietSitsFiveDecibelsLower() {
        assertEquals(-12.0, loudnessGainDb(7.0, VolumeLevel.QUIET, speakerHold = false), 1e-9)
    }

    @Test fun theSpeakerHoldLeavesTheMasterUntouched() {
        assertEquals(0.0, loudnessGainDb(7.0, VolumeLevel.LOUD, speakerHold = true), 1e-9)
        assertEquals(0.0, loudnessGainDb(-2.0, VolumeLevel.LOUD, speakerHold = true), 1e-9)
    }

    @Test fun invalidMetadataNeverChangesTheGain() {
        assertEquals(0.0, loudnessGainDb(Double.NaN, VolumeLevel.NORMAL, speakerHold = false), 1e-9)
        assertEquals(0.0, loudnessGainDb(Double.POSITIVE_INFINITY, VolumeLevel.NORMAL, speakerHold = false), 1e-9)
    }
}
