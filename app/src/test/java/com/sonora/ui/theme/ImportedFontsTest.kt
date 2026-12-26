package com.sonora.ui.theme

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.provider.OpenableColumns
import androidx.test.core.app.ApplicationProvider
import com.sonora.R
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowContentResolver
import java.io.File

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ImportedFontsTest {
    private val context: Context get() = ApplicationProvider.getApplicationContext()
    @Test fun copiesARealFontAndDoesNotDependOnTheOriginalDocument() {
        val source = File(context.cacheDir, "import-test.ttf")
        context.resources.openRawResource(R.font.outfit_variable).use { input -> source.outputStream().use { input.copyTo(it) } }
        val (id, name) = ImportedFonts.importFont(context, Uri.fromFile(source))
        assertEquals("import-test.ttf", name)
        source.delete()
        assertNotNull(ImportedFonts.file(context, id))
        ImportedFonts.remove(context, id)
        assertNull(ImportedFonts.file(context, id))
    }
    @Test fun importsFromContentUriUsingDisplayName() {
        val authority = "com.sonora.test.fonts"
        val uri = Uri.parse("content://$authority/document/msf%3A42")
        val fontBytes = context.resources.openRawResource(R.font.outfit_variable).use { it.readBytes() }
        val provider = object : ContentProvider() {
            override fun onCreate(): Boolean = true
            override fun query(u: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?): Cursor =
                MatrixCursor(arrayOf(OpenableColumns.DISPLAY_NAME)).apply {
                    addRow(arrayOf("Custom Display.otf"))
                }
            override fun getType(u: Uri): String = "font/otf"
            override fun insert(u: Uri, v: ContentValues?): Uri? = null
            override fun delete(u: Uri, s: String?, a: Array<out String>?): Int = 0
            override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<out String>?): Int = 0
            override fun openAssetFile(u: Uri, mode: String): android.content.res.AssetFileDescriptor {
                val tmp = File(this@ImportedFontsTest.context.cacheDir, "provider-font.otf").apply { writeBytes(fontBytes) }
                return android.content.res.AssetFileDescriptor(
                    android.os.ParcelFileDescriptor.open(tmp, android.os.ParcelFileDescriptor.MODE_READ_ONLY),
                    0L,
                    tmp.length(),
                )
            }
        }
        provider.attachInfo(
            context,
            android.content.pm.ProviderInfo().apply { this.authority = authority },
        )
        ShadowContentResolver.registerProviderInternal(authority, provider)
        try {
            val (id, name) = ImportedFonts.importFont(context, uri)
            assertEquals("Custom Display.otf", name)
            assertNotNull(ImportedFonts.file(context, id))
            ImportedFonts.remove(context, id)
            assertNull(ImportedFonts.file(context, id))
        } finally {
            File(context.cacheDir, "provider-font.otf").delete()
        }
    }
    @Test fun sanitizesFilenamesAcrossUriShapesLengthsAndMalformedInputs() {
        assertEquals(
            "import-test.ttf",
            ImportedFonts.sanitizeDisplayName(
                "C:\\Users\\someone\\AppData\\Local\\Temp\\robolectric-123456789012345678901234567890\\cache\\import-test.ttf",
            ),
        )
        assertEquals("Custom.OTF", ImportedFonts.sanitizeDisplayName("primary:Fonts/Sub/Custom.OTF"))
        assertEquals("My Font (Var) 日本語.ttf", ImportedFonts.sanitizeDisplayName("  My Font (Var)\u0000 日本語.ttf  "))
        assertEquals("my.font.v2.ttf", ImportedFonts.sanitizeDisplayName("dir/my.font.v2.ttf"))
        val longName = ImportedFonts.sanitizeDisplayName("a".repeat(180) + ".ttf")
        assertNotNull(longName)
        assertEquals(ImportedFonts.MAX_DISPLAY_NAME_LENGTH, longName!!.length)
        assertTrue(longName.endsWith(".ttf"))
        assertEquals("a".repeat(95) + ".ttf", ImportedFonts.sanitizeDisplayName("a".repeat(95) + "     .ttf"))
        assertNull(ImportedFonts.sanitizeDisplayName(null))
        assertNull(ImportedFonts.sanitizeDisplayName(""))
        assertNull(ImportedFonts.sanitizeDisplayName("   "))
        assertNull(ImportedFonts.sanitizeDisplayName("/"))
        assertNull(ImportedFonts.sanitizeDisplayName("\\"))
        assertNull(ImportedFonts.sanitizeDisplayName("Outfit"))
        assertNull(ImportedFonts.sanitizeDisplayName("document/msf:42"))
        assertNull(ImportedFonts.sanitizeDisplayName(".ttf"))
        assertNull(ImportedFonts.sanitizeDisplayName("   .otf"))
        assertNull(ImportedFonts.sanitizeDisplayName("font.txt"))
        assertNull(ImportedFonts.sanitizeDisplayName("a".repeat(120) + ".woff2"))
    }
    @Test fun rejectsContentUriWithoutDisplayNameOrExtension() {
        val uri = Uri.parse("content://com.sonora.test.missing/document/msf%3A99")
        val provider = object : ContentProvider() {
            override fun onCreate(): Boolean = true
            override fun query(u: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?): Cursor =
                MatrixCursor(arrayOf(OpenableColumns.DISPLAY_NAME))
            override fun getType(u: Uri): String? = null
            override fun insert(u: Uri, v: ContentValues?): Uri? = null
            override fun delete(u: Uri, s: String?, a: Array<out String>?): Int = 0
            override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<out String>?): Int = 0
        }
        ShadowContentResolver.registerProviderInternal("com.sonora.test.missing", provider)
        assertThrows(IllegalArgumentException::class.java) { ImportedFonts.importFont(context, uri) }
    }
    @Test fun rejectsNonFontsOversizedFilesAndExternalPaths() {
        assertNull(ImportedFonts.file(context, "../../other-file"))
        val source = File(context.cacheDir, "bad.ttf").apply { writeText("not a font") }
        assertThrows(Exception::class.java) { ImportedFonts.importFont(context, Uri.fromFile(source)) }
        java.io.RandomAccessFile(source, "rw").use { it.setLength(ImportedFonts.MAX_BYTES.toLong() + 1) }
        assertThrows(IllegalArgumentException::class.java) { ImportedFonts.importFont(context, Uri.fromFile(source)) }
        source.delete()
    }
}
