package com.sonora.data

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateCheckTest {
    @Test fun comparesNumberByNumber() {
        assertTrue(UpdateCheck.isNewer("1.10", "1.9"))
        assertTrue(UpdateCheck.isNewer("2.0.1", "2.0"))
        assertFalse(UpdateCheck.isNewer("1.0", "1.0.0"))
        assertFalse(UpdateCheck.isNewer("0.9", "1.0"))
    }

    private val release = Json.parseToJsonElement(
        """
        {"tag_name":"v0.3.0","html_url":"https://github.com/kuberbassi/Sonora/releases/tag/v0.3.0","body":"Notes",
         "assets":[
          {"name":"Sonora-v0.3.0-armeabi-v7a.apk","browser_download_url":"https://x/v7a.apk","size":9000000},
          {"name":"Sonora-v0.3.0-arm64-v8a.apk","browser_download_url":"https://x/arm64.apk","size":9300000},
          {"name":"Sonora-v0.3.0-universal.apk","browser_download_url":"https://x/universal.apk","size":11800000},
          {"name":"SHA256SUMS.txt","browser_download_url":"https://x/sums","size":300}
         ]}
        """,
    ).jsonObject

    @Test fun picksUniversalApkFirst() {
        val r = UpdateCheck.parse(release, listOf("arm64-v8a", "armeabi-v7a", "armeabi"))!!
        assertEquals("0.3.0", r.version)
        assertEquals("Sonora-v0.3.0-universal.apk", r.apk?.name)
        assertEquals(11_800_000L, r.apk?.bytes)
        assertEquals("SHA256SUMS.txt", r.sums?.name)
        assertEquals("Notes", r.notes)
    }

    @Test fun fallsBackToUniversal() {
        assertEquals("Sonora-v0.3.0-universal.apk", UpdateCheck.parse(release, listOf("riscv64"))?.apk?.name)
    }

    @Test fun readsTheVersionFromAnApkName() {
        assertEquals("0.5.0", Updater.versionOf("Sonora-v0.5.0-arm64-v8a.apk"))
        assertEquals("0.4.10", Updater.versionOf("Sonora-v0.4.10-universal.apk"))
        assertEquals("1.2", Updater.versionOf("Sonora-v1.2-x86_64.apk"))
        assertEquals("1.2.0", Updater.versionOf("Sonora-v1.2.0-arm64-v8a.apk"))
        assertEquals("1.2.0", Updater.versionOf("Sonora-v1.2.0-universal.apk"))
        assertNull(Updater.versionOf("Sonora-TV-v1.2.0.apk"))
        assertNull(Updater.versionOf("Sonora-v0.5.0-arm64-v8a.apk.part"))
        assertNull(Updater.versionOf("notes.txt"))
    }

    @Test fun readsSha256sumOutput() {
        val sums = """
            0f1e2d3c  Sonora-v0.3.0-arm64-v8a.apk
            aabbccdd *Sonora-v0.3.0-universal.apk
        """.trimIndent()
        assertEquals("0f1e2d3c", Updater.expectedSum(sums, "Sonora-v0.3.0-arm64-v8a.apk"))
        assertEquals("aabbccdd", Updater.expectedSum(sums, "Sonora-v0.3.0-universal.apk"))
        assertNull(Updater.expectedSum(sums, "Sonora-v0.3.0-x86_64.apk"))
    }

    @Test fun readsTheLatestReleaseFromWhereTheReleasesPageLeads() {
        val r = UpdateCheck.fromPage("https://github.com/kuberbassi/Sonora/releases/tag/v1.2.0", listOf("arm64-v8a", "armeabi-v7a"))!!
        assertEquals("1.2.0", r.version)
        assertEquals("Sonora-1.2.0-android-universal.apk", r.apk?.name)
        assertEquals("https://github.com/kuberbassi/Sonora/releases/download/v1.2.0/Sonora-1.2.0-android-universal.apk", r.apk?.url)
        assertEquals("https://github.com/kuberbassi/Sonora/releases/download/v1.2.0/checksums-sha256.txt", r.sums?.url)
        assertEquals("Sonora-1.2.0-android-universal.apk", UpdateCheck.fromPage("https://github.com/kuberbassi/Sonora/releases/tag/v1.2.0", listOf("riscv64"))!!.apk?.name)
        // No release yet: the page stays on the release list.
        assertNull(UpdateCheck.fromPage("https://github.com/kuberbassi/Sonora/releases", listOf("arm64-v8a")))
    }

    @Test fun parsesStandardizedAndroidAssetDigestAndChecksums() {
        val digestHex = "a".repeat(64)
        val stdRelease = Json.parseToJsonElement(
            """
            {"tag_name":"v0.5.1","html_url":"https://github.com/kuberbassi/Sonora/releases/tag/v0.5.1","body":"Fixes",
             "assets":[
              {"name":"Sonora-0.5.1-android-universal.apk","browser_download_url":"https://github.com/kuberbassi/Sonora/releases/download/v0.5.1/Sonora-0.5.1-android-universal.apk","size":42000000,"digest":"sha256:$digestHex"},
              {"name":"checksums-sha256.txt","browser_download_url":"https://github.com/kuberbassi/Sonora/releases/download/v0.5.1/checksums-sha256.txt","size":200}
             ]}
            """,
        ).jsonObject
        val r = UpdateCheck.parse(stdRelease, listOf("arm64-v8a"))!!
        assertEquals("0.5.1", r.version)
        assertEquals("Sonora-0.5.1-android-universal.apk", r.apk?.name)
        assertEquals(digestHex, r.apk?.digest)
        assertEquals("checksums-sha256.txt", r.sums?.name)
        assertEquals("0.5.1", Updater.versionOf("Sonora-0.5.1-android-universal.apk"))
        assertTrue(Updater.isTrustedDownloadUrl("https://github.com/kuberbassi/Sonora/releases/download/v0.5.1/Sonora-0.5.1-android-universal.apk"))
        assertFalse(Updater.isTrustedDownloadUrl("https://evil.example/Sonora-0.5.1-android-universal.apk"))
        assertFalse(Updater.isTrustedDownloadUrl("http://github.com/kuberbassi/Sonora/releases/download/v0.5.1/Sonora-0.5.1-android-universal.apk"))
    }

    @Test fun validatesStrictSha256ManifestAndRejectsConflicts() {
        val h1 = "a".repeat(64)
        val h2 = "b".repeat(64)
        val name = "Sonora-0.5.1-android-universal.apk"
        assertEquals(h1, Updater.expectedSha256("${h1.uppercase()}  $name\n", name))
        assertNull(Updater.expectedSha256("0f1e2d3c  $name\n", name))
        assertNull(Updater.expectedSha256("$h1  $name\n$h2  $name\n", name))
        assertEquals(h1, Updater.expectedSha256("$h1  $name\n$h1 *$name\n", name))
    }
}
