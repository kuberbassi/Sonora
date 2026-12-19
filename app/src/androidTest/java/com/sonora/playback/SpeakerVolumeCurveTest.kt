package com.sonora.playback

import android.content.Context
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class SpeakerVolumeCurveTest {
    @Test fun observedPhoneSpeakerCurveHasUsableLevelsAboveTheLimit() {
        assumeTrue(Build.VERSION.SDK_INT >= 28)
        assumeTrue(Build.MODEL.equals("CPH2707", ignoreCase = true))
        val audio = InstrumentationRegistry.getInstrumentation().targetContext
            .getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val max = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
        val limit = max * 3 / 4
        assertTrue(max > 0 && limit < max)
        val base = audio.getStreamVolumeDb(AudioManager.STREAM_MUSIC, limit, AudioDeviceInfo.TYPE_BUILTIN_SPEAKER)
        val peak = audio.getStreamVolumeDb(AudioManager.STREAM_MUSIC, max, AudioDeviceInfo.TYPE_BUILTIN_SPEAKER)
        assertTrue("Speaker volume curve must provide finite dB values", base.isFinite() && peak.isFinite())
        assertTrue("Maximum speaker volume must be at least as loud as the limit", peak >= base)
    }
}
