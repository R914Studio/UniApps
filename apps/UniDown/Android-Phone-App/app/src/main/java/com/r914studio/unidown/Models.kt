package com.r914studio.unidown

// Data shapes, platforms, link helpers and formatting. Port of the iPad app's
// Models.swift (which mirrors Web-App/static/app.js).

import kotlinx.serialization.Serializable
import java.net.URI
import java.util.Locale
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// MARK: Analyze payload (same shape as the server's /api/analyze response)

@Serializable
data class AnalyzeResult(
    val token: String,
    val platform: String,
    val title: String,
    val author: String? = null,
    val items: List<MediaItem>,
) {
    val videos: List<MediaItem> get() = items.filter { it.isVideo }
    val images: List<MediaItem> get() = items.filter { !it.isVideo }
    val hasBothKinds: Boolean get() = videos.isNotEmpty() && images.isNotEmpty()

    /** "Found 2 videos and 1 image." */
    val foundMessage: String
        get() {
            val v = videos.size
            val im = images.size
            val parts = mutableListOf<String>()
            if (v > 0) parts += "$v video${if (v > 1) "s" else ""}"
            if (im > 0) parts += "$im image${if (im > 1) "s" else ""}"
            return "Found ${parts.joinToString(" and ")}."
        }
}

@Serializable
data class MediaItem(
    val index: Int,
    val kind: String,
    val preview: Preview? = null,
    val width: Int? = null,
    val height: Int? = null,
    val duration: Double? = null,
    val qualities: List<QualityOption>,
) {
    val isVideo: Boolean get() = kind == "video"

    /** The highest resolution (the list comes highest first); selected by default. */
    val defaultQuality: Int get() = qualities.firstOrNull()?.id ?: 0

    /**
     * "1920×1080". Videos without a reported size fall back to the best
     * quality's label ("1080p"); images to a size probed from the file.
     */
    fun dimsLabel(probed: PixelSize? = null): String {
        val w = width
        val h = height
        if (w != null && h != null && w > 0 && h > 0) return "$w×$h"
        if (probed != null) return "${probed.width}×${probed.height}"
        if (isVideo) {
            qualities.firstNotNullOfOrNull { Regex("""\d{3,4}p""").find(it.label)?.value }?.let { return it }
        }
        return if (isVideo) "Video" else "Image"
    }

    /** The image's size isn't known yet and can be read from the file. */
    val needsSizeProbe: Boolean get() = !isVideo && !((width ?: 0) > 0 && (height ?: 0) > 0)
}

@Serializable
data class PixelSize(val width: Int, val height: Int)

@Serializable
data class Preview(val url: String, val headers: Map<String, String> = emptyMap())

@Serializable
data class QualityOption(val id: Int, val label: String)

enum class MediaFilter(val key: String) { All("all"), Video("video"), Image("image") }

// MARK: Platforms (mirrors PLATFORMS in Web-App/static/app.js)

data class PlatformInfo(val key: String, val name: String)

object Platforms {
    private val table = listOf(
        PlatformInfo("tiktok", "TikTok") to """(^|\.)tiktok\.com$""",
        PlatformInfo("instagram", "Instagram") to """(^|\.)(instagram\.com|instagr\.am)$""",
        PlatformInfo("facebook", "Facebook") to """(^|\.)(facebook\.com|fb\.watch|fb\.com|fb\.me)$""",
        PlatformInfo("x", "X") to """(^|\.)(x\.com|twitter\.com|t\.co|fxtwitter\.com|vxtwitter\.com|fixupx\.com)$""",
        PlatformInfo("snapchat", "Snapchat") to """(^|\.)snapchat\.com$""",
        PlatformInfo("youtube", "YouTube") to """(^|\.)(youtube\.com|youtu\.be|youtube-nocookie\.com)$""",
        PlatformInfo("pinterest", "Pinterest") to """(^|\.)(pinterest\.(com|[a-z]{2}|co\.[a-z]{2}|com\.[a-z]{2})|pin\.it)$""",
    ).map { (info, pattern) -> info to Regex(pattern) }

    val web = PlatformInfo("web", "Website")

    fun info(key: String): PlatformInfo =
        table.firstOrNull { it.first.key == key }?.first ?: if (key == "web") web else PlatformInfo(key, key)

    fun match(host: String): PlatformInfo? = table.firstOrNull { it.second.containsMatchIn(host) }?.first
}

// MARK: Link helpers (mirrors extractUrl / detect in Web-App/static/app.js)

object LinkText {
    private val urlPattern = Regex("""https?://\S+""")
    private val scheme = Regex("""^https?://""", RegexOption.IGNORE_CASE)
    private val hostChars = Regex("""^[a-z0-9.\-\[\]:]+$""")

    /** Pulls the first URL out of pasted text, adding https:// when missing. */
    fun extractURL(text: String): String {
        var u = urlPattern.find(text)?.value ?: text
        u = u.trim()
        if (u.isNotEmpty() && !scheme.containsMatchIn(u)) u = "https://$u"
        return u
    }

    /** Returns the platform key ("web" for ordinary pages) or null for an invalid URL. */
    fun detect(text: String): String? {
        val candidate = extractURL(text)
        // Like the browser's URL parser: text with spaces or other invalid characters is not a link.
        if (candidate.any { it.isWhitespace() }) return null
        val uri = try { URI(candidate) } catch (_: Exception) { return null }
        val s = uri.scheme?.lowercase(Locale.ROOT)
        if (s != "http" && s != "https") return null
        val host = (uri.host ?: uri.rawAuthority?.substringAfterLast('@')?.substringBefore(':'))
            ?.lowercase(Locale.ROOT)
        if (host.isNullOrEmpty() || !hostChars.matches(host)) return null
        return Platforms.match(host)?.key ?: "web"
    }
}

// MARK: Formatting

object Format {
    fun duration(seconds: Double?): String {
        if (seconds == null || seconds <= 0) return ""
        val s = seconds.roundToInt()
        return "${s / 60}:" + String.format(Locale.ROOT, "%02d", s % 60)
    }

    fun bytes(n: Long): String {
        if (n <= 0) return ""
        val units = listOf("B", "KB", "MB", "GB")
        var value = n.toDouble()
        var i = 0
        while (value >= 1024 && i < units.size - 1) { value /= 1024; i++ }
        return if (i == 0) String.format(Locale.ROOT, "%.0f %s", value, units[i])
        else String.format(Locale.ROOT, "%.1f %s", value, units[i])
    }
}

// MARK: Engine

data class DownloadProgress(val got: Long = 0, val total: Long = 0, val part: Int = 1, val parts: Int = 1) {
    /** Overall fraction across all parts (video + audio), or null if unknown. */
    val fraction: Double?
        get() {
            if (total <= 0) return null
            val partFraction = min(1.0, got.toDouble() / total.toDouble())
            return ((part - 1) + partFraction) / max(parts, 1).toDouble()
        }
}

enum class SavedKind { Image, Video }

data class DownloadedFile(val file: java.io.File, val kind: SavedKind)

class EngineError(message: String) : Exception(message)

interface MediaEngine {
    suspend fun analyze(url: String): AnalyzeResult
    /** Reads an image's pixel size from its file header (null if unknown). */
    suspend fun imageSize(token: String, index: Int): PixelSize? = null
    suspend fun download(
        token: String, item: MediaItem, quality: Int,
        progress: (DownloadProgress) -> Unit,
    ): DownloadedFile
}
