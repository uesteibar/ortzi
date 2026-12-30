package com.uesteibar.ortzi

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.core.content.FileProvider
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

data class SemVer(
    val major: Int,
    val minor: Int,
    val patch: Int,
) : Comparable<SemVer> {
    override fun compareTo(other: SemVer): Int {
        if (major != other.major) return major.compareTo(other.major)
        if (minor != other.minor) return minor.compareTo(other.minor)
        return patch.compareTo(other.patch)
    }

    override fun toString(): String = "$major.$minor.$patch"
}

data class ReleaseAsset(
    val name: String,
    val downloadUrl: String,
)

data class GitHubRelease(
    val tagName: String,
    val draft: Boolean,
    val prerelease: Boolean,
    val assets: List<ReleaseAsset>,
)

data class ChangelogEntry(
    val title: String,
    val text: String,
)

data class ChangelogRelease(
    val version: String,
    val date: String,
    val changes: List<ChangelogEntry>,
)

data class AvailableUpdate(
    val version: SemVer,
    val tagName: String,
    val apkUrl: String,
    val changelogUrl: String?,
    val notes: List<ChangelogRelease> = emptyList(),
)

sealed interface UpdateDownloadState {
    data object Idle : UpdateDownloadState
    data class Downloading(
        val downloadedBytes: Long,
        val totalBytes: Long,
    ) : UpdateDownloadState

    data class ReadyToInstall(
        val apkFile: File,
        val awaitingPermission: Boolean,
    ) : UpdateDownloadState

    data class Failed(val reason: String) : UpdateDownloadState
}

sealed interface ManualUpdateCheckState {
    data object Idle : ManualUpdateCheckState
    data object Checking : ManualUpdateCheckState
    data object UpToDate : ManualUpdateCheckState
    data class Failed(val reason: String) : ManualUpdateCheckState
}

object UpdatePolicy {
    const val ANDROID_TAG_PREFIX = "android-v"
    const val CHECK_INTERVAL_MS = 6L * 60L * 60L * 1000L

    private val strictVersionRegex = Regex("^(\\d+)\\.(\\d+)\\.(\\d+)$")

    fun parseVersion(raw: String): SemVer? {
        val m = strictVersionRegex.matchEntire(raw.trim()) ?: return null
        val major = m.groupValues[1].toIntOrNull() ?: return null
        val minor = m.groupValues[2].toIntOrNull() ?: return null
        val patch = m.groupValues[3].toIntOrNull() ?: return null
        return SemVer(major, minor, patch)
    }

    fun parseInstalledVersion(raw: String): SemVer? =
        parseVersion(raw.trim().substringBefore(' '))

    fun parseAndroidTag(tag: String): SemVer? {
        val trimmed = tag.trim()
        if (!trimmed.startsWith(ANDROID_TAG_PREFIX)) return null
        return parseVersion(trimmed.removePrefix(ANDROID_TAG_PREFIX))
    }

    fun expectedApkName(version: SemVer): String = "Ortzi-$version.apk"

    fun selectNewestUpdate(
        releases: List<GitHubRelease>,
        installedVersionName: String,
    ): AvailableUpdate? {
        val installed = parseInstalledVersion(installedVersionName) ?: return null
        var best: AvailableUpdate? = null
        for (release in releases) {
            if (release.draft || release.prerelease) continue
            val version = parseAndroidTag(release.tagName) ?: continue
            if (version <= installed) continue
            val apkName = expectedApkName(version)
            val apkAsset = release.assets.firstOrNull {
                it.name == apkName && it.downloadUrl.isNotBlank()
            } ?: continue
            val changelogAsset = release.assets.firstOrNull {
                it.name == "changelog.json" && it.downloadUrl.isNotBlank()
            }
            val candidate = AvailableUpdate(
                version = version,
                tagName = release.tagName,
                apkUrl = apkAsset.downloadUrl,
                changelogUrl = changelogAsset?.downloadUrl,
            )
            if (best == null || candidate.version > best.version) {
                best = candidate
            }
        }
        return best
    }

    fun notesBetween(
        releases: List<ChangelogRelease>,
        installedVersionName: String,
        targetVersion: SemVer,
    ): List<ChangelogRelease> {
        val installed = parseInstalledVersion(installedVersionName) ?: return emptyList()
        return releases.filter { entry ->
            val v = parseVersion(entry.version) ?: return@filter false
            v > installed && v <= targetVersion
        }
    }

    fun notesForVersion(
        releases: List<ChangelogRelease>,
        versionName: String,
    ): List<ChangelogRelease> {
        val target = parseInstalledVersion(versionName) ?: return emptyList()
        return releases.filter { entry ->
            parseVersion(entry.version) == target
        }
    }

    /**
     * Returns the release notes to show once after an update, or null on a fresh install or when
     * the version did not advance.
     */
    fun whatsNewAfterUpdate(
        lastSeenVersionName: String?,
        currentVersionName: String,
        bundledReleases: List<ChangelogRelease>,
    ): List<ChangelogRelease>? {
        if (lastSeenVersionName.isNullOrBlank()) return null
        val prev = parseInstalledVersion(lastSeenVersionName) ?: return null
        val curr = parseInstalledVersion(currentVersionName) ?: return null
        if (curr <= prev) return null
        val notes = notesForVersion(bundledReleases, currentVersionName)
        return notes.takeIf { it.isNotEmpty() }
    }

    fun parseGitHubReleases(json: String): List<GitHubRelease> {
        val root = SimpleJson.parse(json) as? List<*> ?: return emptyList()
        val out = ArrayList<GitHubRelease>(root.size)
        for (item in root) {
            val obj = item as? Map<*, *> ?: continue
            val tag = obj["tag_name"] as? String ?: continue
            val draft = obj["draft"] as? Boolean ?: false
            val prerelease = obj["prerelease"] as? Boolean ?: false
            val rawAssets = obj["assets"] as? List<*> ?: emptyList<Any?>()
            val assets = rawAssets.mapNotNull { rawAsset ->
                val a = rawAsset as? Map<*, *> ?: return@mapNotNull null
                val name = a["name"] as? String ?: return@mapNotNull null
                val url = a["browser_download_url"] as? String ?: return@mapNotNull null
                ReleaseAsset(name = name, downloadUrl = url)
            }
            out.add(GitHubRelease(tagName = tag, draft = draft, prerelease = prerelease, assets = assets))
        }
        return out
    }

    fun parseChangelog(json: String): List<ChangelogRelease> {
        val root = SimpleJson.parse(json) as? Map<*, *> ?: return emptyList()
        val rawReleases = root["releases"] as? List<*> ?: return emptyList()
        val out = ArrayList<ChangelogRelease>(rawReleases.size)
        for (item in rawReleases) {
            val obj = item as? Map<*, *> ?: continue
            val version = obj["version"] as? String ?: continue
            val date = obj["date"] as? String ?: ""
            val rawChanges = obj["changes"] as? List<*> ?: emptyList<Any?>()
            val changes = rawChanges.mapNotNull { rawChange ->
                val c = rawChange as? Map<*, *> ?: return@mapNotNull null
                val title = c["title"] as? String ?: return@mapNotNull null
                val text = c["text"] as? String ?: ""
                ChangelogEntry(title = title, text = text)
            }
            out.add(ChangelogRelease(version = version, date = date, changes = changes))
        }
        return out
    }
}

interface UpdateTransport {
    fun fetchText(url: String): String
    fun downloadFile(
        url: String,
        destination: File,
        onProgress: (downloadedBytes: Long, totalBytes: Long) -> Unit,
    )
}

interface UpdateInstaller {
    fun canRequestPackageInstalls(): Boolean
    fun requestInstallPermission(): Boolean
    fun launchInstaller(apkFile: File): String?
}

class AndroidUpdateTransport : UpdateTransport {
    override fun fetchText(url: String): String {
        val conn = openConnection(
            url,
            mapOf(
                "Accept" to "application/vnd.github+json",
                "User-Agent" to "Ortzi-Android",
            ),
        )
        try {
            val code = conn.responseCode
            if (code !in 200..299) {
                throw IOException("Server returned HTTP $code")
            }
            return conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
        } finally {
            conn.disconnect()
        }
    }

    override fun downloadFile(
        url: String,
        destination: File,
        onProgress: (downloadedBytes: Long, totalBytes: Long) -> Unit,
    ) {
        destination.parentFile?.mkdirs()
        val partFile = File(destination.parentFile, "${destination.name}.part")
        val conn = openConnection(url, mapOf("User-Agent" to "Ortzi-Android"))
        try {
            val code = conn.responseCode
            if (code !in 200..299) {
                throw IOException("Download failed (HTTP $code)")
            }
            val total = conn.contentLengthLong
            var downloaded = 0L
            onProgress(0L, total)
            conn.inputStream.use { input ->
                FileOutputStream(partFile).use { output ->
                    val buf = ByteArray(32 * 1024)
                    var lastReported = 0L
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        output.write(buf, 0, n)
                        downloaded += n.toLong()
                        if (downloaded - lastReported >= 64 * 1024 || (total > 0L && downloaded >= total)) {
                            lastReported = downloaded
                            onProgress(downloaded, total)
                        }
                    }
                    output.flush()
                }
            }
            onProgress(downloaded, total)
            if (destination.exists()) {
                destination.delete()
            }
            if (!partFile.renameTo(destination)) {
                throw IOException("Could not save downloaded update")
            }
        } catch (t: Throwable) {
            partFile.delete()
            throw t
        } finally {
            conn.disconnect()
        }
    }

    private fun openConnection(
        url: String,
        headers: Map<String, String>,
    ): HttpURLConnection {
        var current = url
        var redirects = 0
        while (redirects < 5) {
            val conn = URL(current).openConnection() as HttpURLConnection
            conn.instanceFollowRedirects = false
            conn.connectTimeout = 10_000
            conn.readTimeout = 20_000
            headers.forEach { (k, v) -> conn.setRequestProperty(k, v) }
            val code = conn.responseCode
            if (code in 300..399) {
                val next = conn.getHeaderField("Location")
                conn.disconnect()
                if (next.isNullOrBlank()) throw IOException("Empty redirect location")
                current = next
                redirects += 1
                continue
            }
            return conn
        }
        throw IOException("Too many redirects")
    }
}

class AndroidUpdateInstaller(context: Context) : UpdateInstaller {
    private val appContext = context.applicationContext

    override fun canRequestPackageInstalls(): Boolean =
        appContext.packageManager.canRequestPackageInstalls()

    override fun requestInstallPermission(): Boolean {
        return try {
            val intent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${appContext.packageName}"),
            ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            appContext.startActivity(intent)
            true
        } catch (_: Throwable) {
            false
        }
    }

    override fun launchInstaller(apkFile: File): String? {
        return try {
            val uri = FileProvider.getUriForFile(
                appContext,
                "${appContext.packageName}.fileprovider",
                apkFile,
            )
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            appContext.startActivity(intent)
            null
        } catch (t: Throwable) {
            t.message?.takeIf { it.isNotBlank() } ?: "Could not open the system installer."
        }
    }
}

/**
 * Tiny pure-Kotlin JSON parser so update and changelog parsing work identically in JVM unit tests
 * (where Android's org.json stub is inert) and on device without adding any dependency.
 */
internal object SimpleJson {
    fun parse(input: String): Any? {
        val parser = Parser(input)
        val value = parser.parseValue() ?: return null
        parser.skipWhitespace()
        return if (parser.isAtEnd()) value else null
    }

    private class Parser(private val s: String) {
        private var pos = 0

        fun isAtEnd(): Boolean = pos >= s.length

        fun skipWhitespace() {
            while (pos < s.length && s[pos].isWhitespace()) pos++
        }

        fun parseValue(): Any? {
            skipWhitespace()
            if (isAtEnd()) return null
            return when (s[pos]) {
                '{' -> parseObject()
                '[' -> parseArray()
                '"' -> parseString()
                't' -> parseLiteral("true", true)
                'f' -> parseLiteral("false", false)
                'n' -> parseLiteral("null", null)
                '-', in '0'..'9' -> parseNumber()
                else -> null
            }
        }

        private fun parseObject(): Map<String, Any?>? {
            pos++ // '{'
            val map = LinkedHashMap<String, Any?>()
            skipWhitespace()
            if (pos < s.length && s[pos] == '}') {
                pos++
                return map
            }
            while (pos < s.length) {
                skipWhitespace()
                if (pos >= s.length || s[pos] != '"') return null
                val key = parseString() ?: return null
                skipWhitespace()
                if (pos >= s.length || s[pos] != ':') return null
                pos++
                val value = parseValue()
                map[key] = value
                skipWhitespace()
                if (pos >= s.length) return null
                when (s[pos]) {
                    ',' -> pos++
                    '}' -> {
                        pos++
                        return map
                    }
                    else -> return null
                }
            }
            return null
        }

        private fun parseArray(): List<Any?>? {
            pos++ // '['
            val list = ArrayList<Any?>()
            skipWhitespace()
            if (pos < s.length && s[pos] == ']') {
                pos++
                return list
            }
            while (pos < s.length) {
                val value = parseValue()
                list.add(value)
                skipWhitespace()
                if (pos >= s.length) return null
                when (s[pos]) {
                    ',' -> pos++
                    ']' -> {
                        pos++
                        return list
                    }
                    else -> return null
                }
            }
            return null
        }

        private fun parseString(): String? {
            pos++ // '"'
            val sb = StringBuilder()
            while (pos < s.length) {
                val c = s[pos++]
                when (c) {
                    '"' -> return sb.toString()
                    '\\' -> {
                        if (pos >= s.length) return null
                        when (val esc = s[pos++]) {
                            '"' -> sb.append('"')
                            '\\' -> sb.append('\\')
                            '/' -> sb.append('/')
                            'b' -> sb.append('\b')
                            'f' -> sb.append('\u000C')
                            'n' -> sb.append('\n')
                            'r' -> sb.append('\r')
                            't' -> sb.append('\t')
                            'u' -> {
                                if (pos + 4 > s.length) return null
                                val code = s.substring(pos, pos + 4).toIntOrNull(16) ?: return null
                                sb.append(code.toChar())
                                pos += 4
                            }
                            else -> sb.append(esc)
                        }
                    }
                    else -> sb.append(c)
                }
            }
            return null
        }

        private fun parseLiteral(literal: String, result: Any?): Any? {
            if (!s.regionMatches(pos, literal, 0, literal.length)) return null
            pos += literal.length
            return result
        }

        private fun parseNumber(): Number? {
            val start = pos
            if (pos < s.length && s[pos] == '-') pos++
            while (pos < s.length && s[pos].isDigit()) pos++
            var isFloat = false
            if (pos < s.length && s[pos] == '.') {
                isFloat = true
                pos++
                while (pos < s.length && s[pos].isDigit()) pos++
            }
            if (pos < s.length && (s[pos] == 'e' || s[pos] == 'E')) {
                isFloat = true
                pos++
                if (pos < s.length && (s[pos] == '+' || s[pos] == '-')) pos++
                while (pos < s.length && s[pos].isDigit()) pos++
            }
            val raw = s.substring(start, pos)
            return if (isFloat) raw.toDoubleOrNull() else raw.toLongOrNull()
        }
    }
}
