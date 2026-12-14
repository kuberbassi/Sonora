package com.sonora.playback

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioAttributes as PlatformAudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.MediaCodecList
import android.media.Spatializer
import android.os.Build
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MimeTypes
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.audio.AudioCapabilities
import com.sonora.data.NerdStats

/**
 * Route-aware Android Spatializer, head-tracker, Media3 passthrough (E-AC-3 / E-AC-3 JOC),
 * and decoder (ALAC / FLAC / E-AC-3) capability inspector.
 *
 * Ensures Sonora never double-spatializes platform-spatialized or native immersive streams,
 * and never labels ordinary stereo DSP as Dolby Atmos.
 */
object SpatializerCapabilities {
    private val musicAudioAttrs: AudioAttributes = AudioAttributes.Builder()
        .setUsage(C.USAGE_MEDIA)
        .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
        .build()

    @OptIn(UnstableApi::class)
    fun refresh(
        context: Context,
        audioManager: AudioManager?,
        streamMime: String? = null,
        sampleRateHz: Int = 48_000,
        channels: Int = 2,
        sonoraDspRequested: Boolean = false,
        bitPerfectActive: Boolean = false,
        preferredDevice: AudioDeviceInfo? = null,
    ): NerdStats.AudioPolicyMode {
        val am = audioManager ?: context.getSystemService(AudioManager::class.java)
        val routedDevice = preferredDevice ?: activeRouteDevice(am)
        val routeLabel = describeRoute(routedDevice)

        val caps = runCatching {
            AudioCapabilities.getCapabilities(context, musicAudioAttrs, routedDevice)
        }.getOrNull()
        val eac3Supported = caps?.supportsEncoding(C.ENCODING_E_AC3) == true
        val eac3JocSupported = caps?.supportsEncoding(C.ENCODING_E_AC3_JOC) == true

        val codecMimes = queryCodecMimeSupport()
        val alacDecoder = codecMimes.contains("audio/alac")
        val eac3Decoder = codecMimes.contains(MimeTypes.AUDIO_E_AC3)
        val eac3JocDecoder = codecMimes.contains(MimeTypes.AUDIO_E_AC3_JOC)

        var apiSupported = false
        var available = false
        var enabled = false
        var headTracker = false
        var levelLabel = "Requires Android 12L+"
        var canSpatialize = false

        if (Build.VERSION.SDK_INT >= 32 && am != null) {
            apiSupported = true
            @SuppressLint("NewApi")
            val spatializer = runCatching { am.spatializer }.getOrNull()
            if (spatializer != null) {
                available = spatializer.isAvailable
                enabled = spatializer.isEnabled
                val level = spatializer.immersiveAudioLevel
                levelLabel = when (level) {
                    Spatializer.SPATIALIZER_IMMERSIVE_LEVEL_MULTICHANNEL -> "Multichannel Spatializer"
                    Spatializer.SPATIALIZER_IMMERSIVE_LEVEL_OTHER -> "Spatializer (Custom)"
                    Spatializer.SPATIALIZER_IMMERSIVE_LEVEL_NONE -> "None"
                    else -> "Unknown ($level)"
                }
                if (Build.VERSION.SDK_INT >= 33) {
                    headTracker = runCatching { spatializer.isHeadTrackerAvailable }.getOrDefault(false)
                }
                if (available && enabled && !bitPerfectActive) {
                    canSpatialize = canSpatializeStream(spatializer, sampleRateHz, channels)
                }
            }
        }

        val normalizedMime = streamMime?.lowercase().orEmpty()
        val isJocOrImmersiveStream = normalizedMime == MimeTypes.AUDIO_E_AC3_JOC ||
            normalizedMime.contains("iamf") ||
            (normalizedMime == MimeTypes.AUDIO_E_AC3 && channels >= 6)

        val policy = when {
            bitPerfectActive -> NerdStats.AudioPolicyMode.REFERENCE
            isJocOrImmersiveStream && (eac3JocSupported || eac3JocDecoder || eac3Supported || eac3Decoder) ->
                NerdStats.AudioPolicyMode.NATIVE_IMMERSIVE
            canSpatialize -> NerdStats.AudioPolicyMode.PLATFORM_SPATIALIZED
            sonoraDspRequested -> NerdStats.AudioPolicyMode.SONORA_DSP
            else -> NerdStats.AudioPolicyMode.REFERENCE
        }

        val summaryParts = buildList {
            if (apiSupported) {
                add(if (enabled && available) "Spatializer ON ($levelLabel)" else if (available) "Spatializer OFF ($levelLabel)" else "Spatializer unavailable on $routeLabel")
            } else {
                add("Spatializer API unavailable (< Android 12L)")
            }
            if (headTracker) add("Head tracker available")
            add(
                when {
                    eac3JocSupported -> "E-AC-3 JOC passthrough/route supported"
                    eac3Supported -> "E-AC-3 supported"
                    eac3Decoder -> "E-AC-3 software/codec base decoder"
                    else -> "Stereo PCM output route"
                },
            )
            if (alacDecoder) add("ALAC decoder present")
        }

        val report = NerdStats.SpatialCapabilityReport(
            apiSupported = apiSupported,
            available = available,
            enabled = enabled,
            headTrackerAvailable = headTracker,
            immersiveLevelLabel = levelLabel,
            canSpatializeCurrentStream = canSpatialize,
            eac3Supported = eac3Supported || eac3Decoder,
            eac3JocSupported = eac3JocSupported || eac3JocDecoder,
            alacDecoderAvailable = alacDecoder,
            routeLabel = routeLabel,
            summary = summaryParts.joinToString(" · "),
        )
        NerdStats.onSpatialReport(report)
        NerdStats.onSpatialPolicy(policy)
        return policy
    }

    /** Prevents applying Sonora stereo spatial/3D DSP on top of OS Spatializer or Native Immersive output. */
    fun shouldSuppressSonoraStereoSpatializer(policy: NerdStats.AudioPolicyMode): Boolean =
        policy == NerdStats.AudioPolicyMode.PLATFORM_SPATIALIZED ||
            policy == NerdStats.AudioPolicyMode.NATIVE_IMMERSIVE

    @SuppressLint("InlinedApi")
    private fun canSpatializeStream(spatializer: Spatializer, sampleRateHz: Int, channels: Int): Boolean {
        if (Build.VERSION.SDK_INT < 32) return false
        val mask = when (channels.coerceAtLeast(1)) {
            1 -> AudioFormat.CHANNEL_OUT_MONO
            2 -> AudioFormat.CHANNEL_OUT_STEREO
            4 -> AudioFormat.CHANNEL_OUT_QUAD
            6 -> AudioFormat.CHANNEL_OUT_5POINT1
            8 -> AudioFormat.CHANNEL_OUT_7POINT1_SURROUND
            else -> AudioFormat.CHANNEL_OUT_5POINT1
        }
        val attrs = PlatformAudioAttributes.Builder()
            .setUsage(PlatformAudioAttributes.USAGE_MEDIA)
            .setContentType(PlatformAudioAttributes.CONTENT_TYPE_MUSIC)
            .build()
        val fmt = AudioFormat.Builder()
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
            .setSampleRate(sampleRateHz.coerceIn(8000, 192000))
            .setChannelMask(mask)
            .build()
        return runCatching { spatializer.canBeSpatialized(attrs, fmt) }.getOrDefault(false)
    }

    private fun activeRouteDevice(am: AudioManager?): AudioDeviceInfo? {
        val outputs = am?.getDevices(AudioManager.GET_DEVICES_OUTPUTS)?.toList().orEmpty()
        return outputs.firstOrNull {
            it.type == AudioDeviceInfo.TYPE_USB_HEADSET ||
                it.type == AudioDeviceInfo.TYPE_USB_DEVICE ||
                it.type == AudioDeviceInfo.TYPE_BLE_HEADSET ||
                it.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP ||
                it.type == AudioDeviceInfo.TYPE_WIRED_HEADPHONES ||
                it.type == AudioDeviceInfo.TYPE_WIRED_HEADSET ||
                it.type == AudioDeviceInfo.TYPE_HDMI ||
                it.type == AudioDeviceInfo.TYPE_HDMI_EARC
        } ?: outputs.firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }
    }

    private fun describeRoute(dev: AudioDeviceInfo?): String = when (dev?.type) {
        AudioDeviceInfo.TYPE_USB_DEVICE, AudioDeviceInfo.TYPE_USB_HEADSET -> "USB DAC"
        AudioDeviceInfo.TYPE_BLUETOOTH_A2DP -> "Bluetooth A2DP"
        AudioDeviceInfo.TYPE_BLE_HEADSET, AudioDeviceInfo.TYPE_BLE_SPEAKER -> "BLE Audio"
        AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_WIRED_HEADSET -> "Wired Headphones"
        AudioDeviceInfo.TYPE_HDMI, AudioDeviceInfo.TYPE_HDMI_EARC -> "HDMI / AVR"
        AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> "Phone Speaker"
        else -> "Default Audio Output"
    }

    private fun queryCodecMimeSupport(): Set<String> {
        val set = HashSet<String>()
        runCatching {
            val list = MediaCodecList(MediaCodecList.ALL_CODECS).codecInfos
            for (info in list) {
                if (info.isEncoder) continue
                for (type in info.supportedTypes) {
                    val lower = type.lowercase()
                    if (lower.startsWith("audio/")) {
                        set.add(lower)
                    }
                }
            }
        }
        return set
    }
}
