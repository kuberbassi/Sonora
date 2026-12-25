package com.sonora.data.together

import com.sonora.core.RustCore

/**
 * AAC frames packed for a message: each a two-byte big-endian length, then
 * the frame. About a second of 24 kbps speech is some 3 KB.
 * Executed directly in the shared Rust core.
 */
object VoiceFrames {
    fun pack(frames: List<ByteArray>): ByteArray {
        frames.forEach { require(it.size <= 0xFFFF) }
        return RustCore.togetherPackVoice(frames)
            ?: error("Native Rust core unavailable for VoiceFrames.pack")
    }

    /** The frames in [data], or null if it isn't a packing of them. */
    fun unpack(data: ByteArray): List<ByteArray>? =
        RustCore.togetherUnpackVoice(data)
}
