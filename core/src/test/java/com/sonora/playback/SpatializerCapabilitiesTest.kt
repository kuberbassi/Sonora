package com.sonora.playback

import com.sonora.data.NerdStats
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SpatializerCapabilitiesTest {
    @Test
    fun doubleSpatializationGuardSuppressesSonoraStereoEffectsWhenPlatformSpatializedOrImmersive() {
        assertFalse(SpatializerCapabilities.shouldSuppressSonoraStereoSpatializer(NerdStats.AudioPolicyMode.REFERENCE))
        assertFalse(SpatializerCapabilities.shouldSuppressSonoraStereoSpatializer(NerdStats.AudioPolicyMode.SONORA_DSP))
        assertTrue(SpatializerCapabilities.shouldSuppressSonoraStereoSpatializer(NerdStats.AudioPolicyMode.PLATFORM_SPATIALIZED))
        assertTrue(SpatializerCapabilities.shouldSuppressSonoraStereoSpatializer(NerdStats.AudioPolicyMode.NATIVE_IMMERSIVE))
    }

    @Test
    fun policyLabelsAreExplicitAndNeverClaimFakeDolbyAtmos() {
        assertEquals("Reference", NerdStats.AudioPolicyMode.REFERENCE.label)
        assertEquals("Sonora DSP", NerdStats.AudioPolicyMode.SONORA_DSP.label)
        assertEquals("Platform Spatialized", NerdStats.AudioPolicyMode.PLATFORM_SPATIALIZED.label)
        assertEquals("Native Immersive", NerdStats.AudioPolicyMode.NATIVE_IMMERSIVE.label)
        NerdStats.AudioPolicyMode.entries.forEach { mode ->
            assertFalse(mode.label.contains("Atmos", ignoreCase = true))
        }
    }
}
