package com.r914studio.unitv

// The TV guide: the provider's whole XMLTV file (xmltv.php), downloaded in
// the background, kept on disk for a few hours and looked up per channel.
// Port of the iPad app's Guide.swift.

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.xml.sax.Attributes
import org.xml.sax.InputSource
import org.xml.sax.helpers.DefaultHandler
import java.io.ByteArrayInputStream
import java.io.File
import java.io.InputStream
import javax.xml.parsers.SAXParserFactory

/** The guide on disk is used again for this long. */
const val GUIDE_MAX_AGE_MS = 6 * 3600 * 1000L
/** Programmes that ended longer ago than this are dropped while parsing. */
private const val KEEP_PAST_SECS = 8 * 86400L

data class Programme(
    /** Unix seconds. */
    val start: Long,
    val stop: Long,
    val title: String,
    val desc: String,
    /** Start in the server's own time, as catch-up URLs want it: "YYYY-MM-DD:HH-MM". */
    val startServer: String,
) {
    val id: Long get() = start
    val minutes: Int get() = ((stop - start + 59) / 60).toInt()

    /** How far into the programme `now` is, 0...1. */
    fun progress(now: Long): Double {
        if (stop <= start) return 0.0
        return ((now - start).toDouble() / (stop - start)).coerceIn(0.0, 1.0)
    }
}

class Guide(
    /** Programmes per channel id (lowercase), sorted by start. */
    val byChannel: Map<String, List<Programme>> = emptyMap(),
) {
    fun programmes(epgID: String): List<Programme> = if (epgID.isEmpty()) emptyList() else byChannel[epgID.lowercase()] ?: emptyList()
    val channels: Int get() = byChannel.size
}

fun nowSecs(): Long = System.currentTimeMillis() / 1000

/** Loads the guide from disk if recent (unless `force`), else downloads it. */
suspend fun fetchGuide(creds: Creds, force: Boolean): Guide = withContext(Dispatchers.IO) {
    val file = File(creds.cacheDir, "xmltv.xml")
    val fresh = file.exists() && System.currentTimeMillis() - file.lastModified() < GUIDE_MAX_AGE_MS
    if (!(fresh && !force)) {
        try {
            val url = creds.xmltvURL ?: throw AppError("Bad server address.")
            val data = download(url)
            file.parentFile?.mkdirs()
            runCatching { file.writeBytes(data) }
            return@withContext parseXMLTV(ByteArrayInputStream(data), nowSecs())
        } catch (e: Exception) {
            // Offline: an old guide is better than none.
            if (!file.exists()) throw e
        }
    }
    file.inputStream().use { parseXMLTV(it, nowSecs()) }
}

/** Reads XMLTV programmes (ending after `now` minus a week or so). */
fun parseXMLTV(input: InputStream, now: Long): Guide {
    val reader = XMLTVReader(now - KEEP_PAST_SECS)
    try {
        val factory = SAXParserFactory.newInstance()
        val parser = factory.newSAXParser()
        val xml = parser.xmlReader
        xml.contentHandler = reader
        // Never fetch the DTD a guide may point to.
        xml.setEntityResolver { _, _ -> InputSource(ByteArrayInputStream(ByteArray(0))) }
        xml.parse(InputSource(input))
    } catch (e: Exception) {
        // A broken file: keep what was read before the error.
    }
    return Guide(reader.byChannel.mapValues { (_, list) ->
        val seen = HashSet<Long>()
        list.sortedBy { it.start }.filter { seen.add(it.start) }
    })
}

private class XMLTVReader(val oldest: Long) : DefaultHandler() {
    val byChannel = HashMap<String, MutableList<Programme>>()
    private var channel: String? = null
    private var start = 0L
    private var stop = 0L
    private var startServer = ""
    private val title = StringBuilder()
    private val desc = StringBuilder()
    private var field = 0 // 0 none, 1 title, 2 desc

    override fun startElement(uri: String?, localName: String?, qName: String?, attrs: Attributes) {
        when (qName?.ifEmpty { null } ?: localName) {
            "programme" -> {
                title.setLength(0)
                desc.setLength(0)
                val s = attrs.getValue("start")?.let(::xmltvTime)
                val t = attrs.getValue("stop")?.let(::xmltvTime)
                if (s != null && t != null && t > oldest) {
                    channel = (attrs.getValue("channel") ?: "").lowercase()
                    start = s
                    stop = t
                    startServer = serverTime(attrs.getValue("start"))
                } else {
                    channel = null
                }
            }
            "title" -> if (channel != null && title.isEmpty()) field = 1
            "desc" -> if (channel != null && desc.isEmpty()) field = 2
        }
    }

    override fun characters(ch: CharArray, startAt: Int, length: Int) {
        when (field) {
            1 -> title.appendRange(ch, startAt, startAt + length)
            2 -> desc.appendRange(ch, startAt, startAt + length)
        }
    }

    override fun endElement(uri: String?, localName: String?, qName: String?) {
        when (qName?.ifEmpty { null } ?: localName) {
            "title", "desc" -> field = 0
            "programme" -> {
                channel?.let {
                    byChannel.getOrPut(it) { mutableListOf() }
                        .add(Programme(start, stop, title.toString().trim(), desc.toString().trim(), startServer))
                }
                channel = null
            }
        }
    }
}

/** "20261118010000 +0100" -> Unix seconds. */
fun xmltvTime(s: String): Long? {
    val t = s.trim()
    if (t.length < 14 || !t.substring(0, 14).all { it in '0'..'9' }) return null
    fun n(a: Int, b: Int) = t.substring(a, b).toInt()
    var secs = daysFromCivil(n(0, 4), n(4, 6), n(6, 8)) * 86400L + n(8, 10) * 3600 + n(10, 12) * 60 + n(12, 14)
    val tz = t.substring(14).trim()
    if (tz.length == 5 && (tz[0] == '+' || tz[0] == '-')) {
        val h = tz.substring(1, 3).toIntOrNull()
        val m = tz.substring(3, 5).toIntOrNull()
        if (h != null && m != null) {
            val off = h * 3600L + m * 60
            secs -= if (tz[0] == '-') -off else off
        }
    }
    return secs
}

/** "20261118010000 +0100" -> "2026-11-18:01-00". */
fun serverTime(s: String): String {
    if (s.length < 12) return ""
    return "${s.substring(0, 4)}-${s.substring(4, 6)}-${s.substring(6, 8)}:${s.substring(8, 10)}-${s.substring(10, 12)}"
}

/** Days since 1970-01-01 of a proleptic Gregorian date. */
fun daysFromCivil(y0: Int, m: Int, d: Int): Long {
    val y = if (m <= 2) y0 - 1 else y0
    val era = (if (y >= 0) y else y - 399) / 400
    val yoe = y - era * 400
    val mp = (m + 9) % 12
    val doy = (153 * mp + 2) / 5 + d - 1
    val doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
    return era * 146097L + doe - 719468
}
