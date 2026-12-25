package com.sonora.data.connect

import com.sonora.core.RustCore
import java.io.ByteArrayOutputStream
import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

/**
 * A person's own devices. One secret, held by each of them, names the group
 * on the relays and encrypts what it says there. Relays see only [tag] and
 * ciphertext; whoever has the secret is one of the devices.
 */
class ConnectGroup(val secret: ByteArray) {
    init { require(secret.size == SIZE) }

    /** What relays file the group's messages under; reveals nothing about the secret. */
    val tag: String by lazy {
        RustCore.connectGroupCipher("connect_group_tag", encoded)
            ?: error("Native Rust core unavailable for Connect group tag")
    }

    /** Encrypts [plain] as base64(iv || ciphertext), bound to this group's tag. */
    fun seal(plain: String): String =
        RustCore.connectGroupCipher("connect_group_seal", encoded, plain)
            ?: error("Connect sealing failed")

    /** The plain text of a [seal]ed message, or null if it isn't this group's. */
    fun open(sealed: String): String? =
        RustCore.connectGroupCipher("connect_group_open", encoded, sealed)

    val encoded: String get() = Base64.getUrlEncoder().withoutPadding().encodeToString(secret)

    /** Links that add a device to the group. The secret is in the fragment, which never reaches a server. */
    val appLink: String get() = "sonora://connect/#$encoded"
    val webLink: String get() = "$WEB_PLAYER#/settings/devices?join=$encoded"

    override fun equals(other: Any?) = other is ConnectGroup && other.secret.contentEquals(secret)
    override fun hashCode() = secret.contentHashCode()

    companion object {
        const val SIZE = 32
        const val WEB_PLAYER = "https://sonora.kuberbassi.com/player/"
        private val random = SecureRandom()
        private val ENCODED = Regex("[A-Za-z0-9_-]{43}")
        private val WEB_SECRET = Regex("[?&#](?:join|connect)=([A-Za-z0-9_-]{43})")

        fun generate() = ConnectGroup(ByteArray(SIZE).also(random::nextBytes))

        /** A group from a link or the bare secret; null for anything else. */
        fun parse(text: String?): ConnectGroup? {
            val value = text?.trim() ?: return null
            val raw = when {
                value.startsWith("sonora://connect/#") -> value.removePrefix("sonora://connect/#")
                value.startsWith(WEB_PLAYER) -> WEB_SECRET.find(value)?.groupValues?.get(1).orEmpty()
                "://" in value -> return null
                else -> value
            }
            if (!raw.matches(ENCODED)) return null
            return runCatching { ConnectGroup(Base64.getUrlDecoder().decode(raw)) }.getOrNull()
        }

        /** HKDF-SHA256 (RFC 5869) with an empty salt (used by WatchMail). */
        fun hkdf(ikm: ByteArray, info: String, length: Int): ByteArray {
            val mac = Mac.getInstance("HmacSHA256")
            mac.init(SecretKeySpec(ByteArray(32), "HmacSHA256"))
            val prk = mac.doFinal(ikm)
            mac.init(SecretKeySpec(prk, "HmacSHA256"))
            val out = ByteArrayOutputStream()
            var block = ByteArray(0)
            var i = 1
            while (out.size() < length) {
                mac.update(block)
                mac.update(info.toByteArray())
                mac.update(i.toByte())
                block = mac.doFinal()
                out.write(block)
                i++
            }
            return out.toByteArray().copyOf(length)
        }
    }
}
