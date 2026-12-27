package com.sonora.playback

import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import com.sonora.data.settings.VolumeLevel
import java.util.Locale

internal val DISCORD_LOSSLESS_CODECS = listOf("FLAC", "ALAC", "WAV", "AIFF", "DSD", "WavPack", "APE")

/** Formats the playing stream quality to match the quality badge wording. */
internal fun discordQuality(p: Player): String? {
    val format = (p as? ExoPlayer)?.audioFormat ?: return null
    val flac = LosslessAudioPolicy.streamInfo(format)
    val info = AudioFormatInfo(
        codec = (format.codecs ?: format.sampleMimeType?.substringAfter('/'))?.uppercase(),
        mime = format.sampleMimeType,
        bitrateKbps = format.bitrate.takeIf { b -> b > 0 }?.div(1000),
        sampleRateHz = flac?.rate ?: format.sampleRate.takeIf { r -> r > 0 },
        channels = flac?.channels ?: format.channelCount.takeIf { c -> c > 0 },
        bitDepth = flac?.bits ?: when (format.pcmEncoding) {
            C.ENCODING_PCM_8BIT -> 8
            C.ENCODING_PCM_16BIT -> 16
            C.ENCODING_PCM_24BIT -> 24
            C.ENCODING_PCM_32BIT -> 32
            else -> null
        },
    )
    val lossless = (info.bitrateKbps ?: 0) >= 700 ||
        info.codec?.let { c -> DISCORD_LOSSLESS_CODECS.any { c.contains(it, ignoreCase = true) } } == true
    val parts = buildList {
        if (lossless) {
            add("Lossless")
            info.bitDepth?.let { add("$it-bit") }
        } else {
            bestKbps(info, MeasuredBitrate.kbps.value, null)?.takeIf { it > 0 }?.let { add("$it kbps") }
        }
        info.sampleRateHz?.let { add(discordKhz(it)) }
    }
    return parts.joinToString(" · ").ifEmpty { null }
}

internal fun discordKhz(hz: Int): String =
    String.format(Locale.ROOT, "%.1f", hz / 1000.0).removeSuffix(".0") + " kHz"

/** Attenuation gain in dB toward [level] without boosting above the original signal. */
internal fun loudnessGainDb(loudnessDb: Double, level: VolumeLevel, speakerHold: Boolean): Double {
    if (speakerHold || !loudnessDb.isFinite()) return 0.0
    return (-loudnessDb + level.offsetDb).coerceAtMost(0.0)
}
