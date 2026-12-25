package com.sonora.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RustCoreContractTest {
    @Test
    fun contractDescriptorMatchesRustCoreOverJni() {
        assertTrue("Expected RustCore.available on host JVM", RustCore.available)
        val descriptor = RustCore.contractInfo()
        assertNotNull("Expected contract_info response", descriptor)
        descriptor!!
        assertEquals(RustCore.CONTRACT_VERSION, descriptor.version)
        assertEquals(RustCore.version(), descriptor.core_version)
        assertTrue(descriptor.supports_epoch)
        assertTrue(descriptor.supports_cancel)
        assertEquals(
            RustCore.CoreErrorCode.entries.toSet(),
            descriptor.error_codes.toSet(),
        )
    }

    @Test
    fun dispatchContractEchoesEpochAndClassifiesErrors() {
        assertTrue(RustCore.available)
        val ok = RustCore.dispatchContract("contract_info", "{}", epoch = 42L)
        assertTrue("Expected ContractResult.Ok, got $ok", ok is RustCore.ContractResult.Ok)
        ok as RustCore.ContractResult.Ok
        assertEquals(RustCore.CONTRACT_VERSION, ok.version)
        assertEquals(42L, ok.epoch)

        val err = RustCore.dispatchContract("definitely_missing_action", "{}", epoch = 77L)
        assertTrue("Expected ContractResult.Err, got $err", err is RustCore.ContractResult.Err)
        err as RustCore.ContractResult.Err
        assertEquals(RustCore.CONTRACT_VERSION, err.version)
        assertEquals(77L, err.epoch)
        assertEquals(RustCore.CoreErrorCode.invalid_input, err.error.code)
        assertFalse(err.error.retryable)
    }

    @Test
    fun phase3aAnd3bHelpersExecuteOverLiveJni() {
        assertTrue(RustCore.available)
        assertEquals("5f6b", RustCore.sponsorblockHashPrefix("dQw4w9WgXcQ"))
        assertEquals("K7QXM2PA9DTE", RustCore.togetherParseCode("https://sonora.kuberbassi.com/together/#code=k7qx-m2pa-9dte"))
        assertEquals(true, RustCore.shouldReportYouTubePlay("dQw4w9WgXcQ", 30_000L, 212_000L))
        assertEquals(false, RustCore.shouldReportYouTubePlay("local_1", 60_000L, 120_000L))
        assertEquals("Song", RustCore.albumBareTitle("Song (From \"Film\")"))
        assertEquals(true, RustCore.albumSameTitle("Song (Official Video)", "Song"))
        assertEquals("Jeeva", RustCore.albumFromTitle("Song [From the film \"Jeeva\"]"))
        assertEquals(true, RustCore.albumSharesArtist("Asha Bhosle & R. D. Burman", "Rahul Dev Burman"))
        assertNotNull(RustCore.eqPresets())
        assertNotNull(RustCore.snapshot())
        assertNotNull(RustCore.listPlaylists())
        assertNotNull(RustCore.listPlaylistFolders())
        assertNotNull(RustCore.listFollowedArtists())
        assertNotNull(RustCore.getConfig())
        assertNotNull(RustCore.replayStats(0L))
    }
}
