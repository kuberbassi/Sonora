package com.sonora.data

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.provider.Settings
import androidx.core.content.IntentCompat
import androidx.core.net.toUri
import com.sonora.core.BuildConfig
import com.sonora.data.DebugLog as Log
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import okhttp3.Request

/**
 * Downloads a release's APK and hands it to Android's package installer,
 * which shows its own confirmation. The file is checked against the
 * release's SHA256SUMS first. Android itself refuses an APK signed with a
 * different key than the installed app.
 */
object Updater {
    private const val TAG = "Updater"

    /** Whether Android lets the app install apps; if not, [allowInstallsIntent] opens the switch. */
    fun canInstall(context: Context) = context.packageManager.canRequestPackageInstalls()

    fun allowInstallsIntent(context: Context) =
        Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, "package:${context.packageName}".toUri())

    private fun dir(context: Context) = File(context.cacheDir, "updates")
    private val VERSION_IN_NAME = Regex("""^Sonora-v?([0-9][0-9.]*)-[A-Za-z0-9_\-]+\.apk$""")

    /** Restricts APK and checksum downloads strictly to official Sonora GitHub Releases URLs. */
    internal fun isTrustedDownloadUrl(raw: String): Boolean {
        val uri = runCatching { java.net.URI(raw.trim()) }.getOrNull() ?: return false
        return uri.scheme.equals("https", ignoreCase = true) &&
            uri.userInfo == null &&
            uri.host.equals("github.com", ignoreCase = true) &&
            uri.path.orEmpty().startsWith("/kuberbassi/Sonora/releases/download/")
    }

    /** The version an update APK's file name carries (supports both Sonora-0.5.1-android-universal.apk and legacy Sonora-v0.5.0-*.apk). */
    internal fun versionOf(fileName: String): String? = VERSION_IN_NAME.find(fileName)?.groupValues?.get(1)

    /** Update APKs kept from earlier downloads, in bytes. */
    fun cachedBytes(context: Context): Long =
        dir(context).listFiles().orEmpty().sumOf { it.length() }

    /** Deletes every downloaded update APK. */
    fun deleteCached(context: Context): Boolean = dir(context).deleteRecursively()

    /**
     * Deletes downloads this version no longer needs: the APK of the
     * version now installed (or an older one), and unfinished downloads.
     */
    fun clearInstalled(context: Context) {
        dir(context).listFiles().orEmpty().forEach { f ->
            val version = versionOf(f.name)
            if (version == null || !UpdateCheck.isNewer(version, BuildConfig.VERSION_NAME)) f.delete()
        }
    }

    /**
     * Downloads [release]'s APK into the cache, reporting 0..1 to
     * [onProgress]; checks it and returns the file. An APK already
     * downloaded for this release is used again without fetching it.
     */
    suspend fun download(context: Context, release: UpdateCheck.Release, onProgress: (Float) -> Unit): File = withContext(Dispatchers.IO) {
        val apk = release.apk ?: throw IOException("This release has no APK for this phone")
        if (!isTrustedDownloadUrl(apk.url)) {
            throw IOException("Refusing to download APK from untrusted source")
        }
        val dir = dir(context).apply { mkdirs() }
        // Require headroom before writing to avoid partial updates filling cache storage.
        val minFreeBytes = maxOf(apk.bytes * 2L, 128L * 1024L * 1024L)
        if (dir.usableSpace in 1 until minFreeBytes) {
            throw IOException("Not enough free space to download the update")
        }
        // Resolve the expected SHA-256 up front; cross-check GitHub digest and checksum manifest when both exist.
        val sumsHash = release.sums?.let { sums ->
            if (!isTrustedDownloadUrl(sums.url)) throw IOException("Refusing to fetch checksums from untrusted source")
            listedSum(sums, apk.name)
        }
        val expectedHash = when {
            apk.digest != null && sumsHash != null -> {
                if (!apk.digest.equals(sumsHash, ignoreCase = true)) {
                    throw IOException("Release checksum mismatch between GitHub digest and manifest")
                }
                sumsHash
            }
            apk.digest != null -> apk.digest
            sumsHash != null -> sumsHash
            else -> throw IOException("This release has no SHA-256 checksum; refusing unverified install")
        }
        if (expectedHash.length != 64 || !expectedHash.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) {
            throw IOException("Invalid SHA-256 checksum; refusing unverified install")
        }
        // Only this release's APK is worth keeping.
        dir.listFiles().orEmpty().filter { it.name != apk.name }.forEach { it.delete() }
        val target = File(dir, apk.name)
        if (target.isFile && target.length() > 0 && (apk.bytes <= 0 || target.length() == apk.bytes)) {
            if (expectedHash.equals(sha256(target), ignoreCase = true)) {
                onProgress(1f)
                return@withContext target
            }
            target.delete()
        }
        val part = File(dir, apk.name + ".part")
        val digest = MessageDigest.getInstance("SHA-256")
        try {
            Http.client.newCall(Request.Builder().url(apk.url).build()).execute().use { r ->
                if (!r.isSuccessful) throw IOException("GitHub answered ${r.code}")
                val body = r.body ?: throw IOException("Empty download")
                val total = body.contentLength().takeIf { it > 0 } ?: apk.bytes
                body.byteStream().use { input ->
                    part.outputStream().use { out ->
                        val buffer = ByteArray(64 * 1024)
                        var done = 0L
                        while (true) {
                            ensureActive()
                            val n = input.read(buffer)
                            if (n < 0) break
                            out.write(buffer, 0, n)
                            digest.update(buffer, 0, n)
                            done += n
                            if (total > 0) onProgress((done.toFloat() / total).coerceIn(0f, 1f))
                        }
                    }
                }
            }
            if (apk.bytes > 0 && part.length() != apk.bytes) {
                part.delete()
                throw IOException("The download stopped before the end; try again")
            }
            val actual = digest.digest().hex()
            if (!expectedHash.equals(actual, ignoreCase = true)) {
                part.delete()
                throw IOException("The download is damaged (checksum mismatch)")
            }
            if (!part.renameTo(target)) throw IOException("Couldn't save the download")
            target
        } catch (e: Throwable) {
            part.delete()
            throw e
        }
    }

    private fun listedSum(sums: UpdateCheck.Asset, fileName: String): String? =
        Http.client.newCall(Request.Builder().url(sums.url).build()).execute().use { r ->
            if (!r.isSuccessful) throw IOException("Couldn't fetch the checksums (${r.code})")
            expectedSha256(r.body?.string().orEmpty(), fileName)
        }

    private fun sha256(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buffer)
                if (n < 0) break
                digest.update(buffer, 0, n)
            }
        }
        return digest.digest().hex()
    }

    private fun ByteArray.hex() = joinToString("") { "%02x".format(it) }

    /** The hash `sha256sum` lists for [fileName]. */
    internal fun expectedSum(sums: String, fileName: String): String? =
        sums.lineSequence().map { it.trim().split(Regex("\\s+"), limit = 2) }
            .firstOrNull { it.size == 2 && it[1].removePrefix("*") == fileName }
            ?.get(0)

    /** Strict 64-hex SHA-256 lookup rejecting malformed hashes and conflicting duplicate entries. */
    internal fun expectedSha256(sums: String, fileName: String): String? {
        var found: String? = null
        for (line in sums.lineSequence()) {
            val parts = line.trim().split(Regex("\\s+"), limit = 2)
            if (parts.size != 2) continue
            if (!parts[1].removePrefix("*").equals(fileName, ignoreCase = true)) continue
            val hash = parts[0]
            if (hash.length != 64 || !hash.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) {
                return null
            }
            val normalized = hash.lowercase()
            if (found != null && found != normalized) return null
            found = normalized
        }
        return found
    }

    /** Starts installing [apk]; attempts unattended update on Android 12+ when permitted, else shows system prompt. */
    fun install(context: Context, apk: File) {
        if (!canInstall(context)) {
            throw SecurityException("Permission to install updates from Sonora is required")
        }
        val installer = context.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(context.packageName)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
            }
        }
        val id = installer.createSession(params)
        try {
            installer.openSession(id).use { session ->
                session.openWrite("base.apk", 0, apk.length()).use { out ->
                    apk.inputStream().use { it.copyTo(out) }
                    session.fsync(out)
                }
                val status = PendingIntent.getBroadcast(
                    context,
                    id,
                    Intent(context, StatusReceiver::class.java),
                    PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                )
                session.commit(status.intentSender)
            }
        } catch (e: Exception) {
            // A session left open holds its copy of the APK until Android clears it, days later.
            runCatching { installer.abandonSession(id) }
            throw e
        }
    }

    /** The installer's answers: the confirmation to show, or why it failed. */
    class StatusReceiver : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
                PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                    IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java)
                        ?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        ?.let(context::startActivity)
                }
                PackageInstaller.STATUS_SUCCESS -> Unit // the app restarts as the new version
                else -> {
                    val message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
                    Log.w(TAG, "Install failed: $status $message")
                    val text = when (status) {
                        PackageInstaller.STATUS_FAILURE_CONFLICT, PackageInstaller.STATUS_FAILURE_INCOMPATIBLE ->
                            "This update is signed differently from the installed app. Uninstall Sonora, then install the update."
                        PackageInstaller.STATUS_FAILURE_ABORTED -> "Update cancelled"
                        PackageInstaller.STATUS_FAILURE_STORAGE -> "Not enough space for the update"
                        else -> "Update failed${message?.let { ": $it" } ?: ""}"
                    }
                    Pills.error(text, context)
                }
            }
        }
    }
}
