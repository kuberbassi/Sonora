package com.sonora.playback

import android.media.AudioFormat
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DecoderCounters
import androidx.media3.exoplayer.analytics.AnalyticsListener
import androidx.media3.exoplayer.audio.AudioSink
import com.sonora.data.NerdStats

/**
 * Reports the decode, channel layout, underrun health, and output stages to [NerdStats.pipeline]
 * for the Signal Path panel: decoder opened, internal PCM format, channel layout, and hardware AudioTrack config.
 */
@OptIn(UnstableApi::class)
internal object PipelineTelemetry : AnalyticsListener {
    override fun onAudioEnabled(eventTime: AnalyticsListener.EventTime, decoderCounters: DecoderCounters) {
        NerdStats.onPipeline { it.copy(underrunCount = 0L, sinkErrorCount = 0L) }
    }

    override fun onAudioDecoderInitialized(
        eventTime: AnalyticsListener.EventTime,
        decoderName: String,
        initializedTimestampMs: Long,
        initializationDurationMs: Long,
    ) {
        NerdStats.onPipeline { it.copy(decoderName = decoderName) }
    }

    override fun onAudioInputFormatChanged(
        eventTime: AnalyticsListener.EventTime,
        format: Format,
        decoderReuseEvaluation: androidx.media3.exoplayer.DecoderReuseEvaluation?,
    ) {
        val out = if (format.sampleMimeType == androidx.media3.common.MimeTypes.AUDIO_RAW) {
            encodingLabel(format.pcmEncoding)
        } else {
            null
        }
        NerdStats.onPipeline {
            it.copy(
                decoderOutput = out ?: it.decoderOutput,
                outputChannelLayout = it.outputChannelLayout ?: channelCountToLayout(format.channelCount),
            )
        }
    }

    override fun onAudioTrackInitialized(
        eventTime: AnalyticsListener.EventTime,
        audioTrackConfig: AudioSink.AudioTrackConfig,
    ) {
        val channels = Integer.bitCount(audioTrackConfig.channelConfig).takeIf { it > 0 }
        val bytesPerFrame = bytesPerSample(audioTrackConfig.encoding) * (channels ?: 2).coerceAtLeast(1)
        val frames = if (bytesPerFrame > 0) audioTrackConfig.bufferSize / bytesPerFrame else null
        NerdStats.onPipeline {
            it.copy(
                decoderOutput = it.decoderOutput ?: encodingLabel(audioTrackConfig.encoding),
                outputSampleRateHz = audioTrackConfig.sampleRate,
                outputEncoding = encodingLabel(audioTrackConfig.encoding),
                outputChannels = channels,
                outputChannelLayout = channelMaskToLayout(audioTrackConfig.channelConfig, channels),
                bufferFrames = frames,
                bufferMs = frames?.let { f -> (f * 1000L / audioTrackConfig.sampleRate.coerceAtLeast(1)).toInt() },
                offload = audioTrackConfig.offload,
            )
        }
    }

    override fun onAudioUnderrun(
        eventTime: AnalyticsListener.EventTime,
        bufferSize: Int,
        bufferSizeMs: Long,
        elapsedSinceLastFeedMs: Long,
    ) {
        NerdStats.onPipeline { it.copy(underrunCount = it.underrunCount + 1L) }
    }

    override fun onAudioSinkError(eventTime: AnalyticsListener.EventTime, audioSinkError: Exception) {
        NerdStats.onPipeline { it.copy(sinkErrorCount = it.sinkErrorCount + 1L) }
    }

    override fun onAudioDecoderReleased(eventTime: AnalyticsListener.EventTime, decoderName: String) {
        NerdStats.onPipeline { it.copy(decoderName = null, decoderOutput = null) }
    }

    private fun encodingLabel(encoding: Int): String? = when (encoding) {
        C.ENCODING_PCM_8BIT -> "8-bit PCM"
        C.ENCODING_PCM_16BIT -> "16-bit PCM"
        C.ENCODING_PCM_24BIT, C.ENCODING_PCM_24BIT_BIG_ENDIAN -> "24-bit PCM"
        C.ENCODING_PCM_32BIT, C.ENCODING_PCM_32BIT_BIG_ENDIAN -> "32-bit PCM"
        C.ENCODING_PCM_FLOAT -> "Float32"
        C.ENCODING_E_AC3 -> "E-AC-3 Bitstream"
        C.ENCODING_E_AC3_JOC -> "E-AC-3 JOC Bitstream"
        C.ENCODING_AC3 -> "AC-3 Bitstream"
        C.ENCODING_INVALID, Format.NO_VALUE -> null
        else -> "Passthrough"
    }

    private fun channelMaskToLayout(mask: Int, count: Int?): String? = when (mask) {
        AudioFormat.CHANNEL_OUT_MONO -> "Mono"
        AudioFormat.CHANNEL_OUT_STEREO -> "Stereo"
        AudioFormat.CHANNEL_OUT_QUAD -> "Quad (4.0)"
        AudioFormat.CHANNEL_OUT_5POINT1 -> "5.1 Surround"
        AudioFormat.CHANNEL_OUT_7POINT1_SURROUND -> "7.1 Surround"
        else -> count?.let(::channelCountToLayout)
    }

    private fun channelCountToLayout(count: Int): String? = when (count) {
        1 -> "Mono"
        2 -> "Stereo"
        3 -> "2.1"
        4 -> "Quad (4.0)"
        6 -> "5.1 Surround"
        8 -> "7.1 Surround"
        in 3..16 -> "${count}ch PCM"
        else -> null
    }

    private fun bytesPerSample(encoding: Int): Int = when (encoding) {
        C.ENCODING_PCM_8BIT -> 1
        C.ENCODING_PCM_16BIT -> 2
        C.ENCODING_PCM_24BIT, C.ENCODING_PCM_24BIT_BIG_ENDIAN -> 3
        C.ENCODING_PCM_32BIT, C.ENCODING_PCM_32BIT_BIG_ENDIAN, C.ENCODING_PCM_FLOAT -> 4
        else -> 0
    }
}
