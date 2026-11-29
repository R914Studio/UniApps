package com.r914studio.unitv

// Xtream Codes API client (player_api.php): the account, live channels,
// movies and series. The big lists are kept on disk so the app starts
// quickly; Reload fetches them again. Port of the iPad app's Xtream.swift.

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withContext
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import java.io.File
import java.util.Locale
import java.util.concurrent.TimeUnit

/** Lists older than this are fetched again on start. */
const val CATALOG_MAX_AGE_MS = 12 * 3600 * 1000L
const val USER_AGENT = "UNITV/0.2"

/** An error with a message meant for the screen. */
class AppError(message: String) : Exception(message)

val http: OkHttpClient = OkHttpClient.Builder()
    .connectTimeout(30, TimeUnit.SECONDS)
    .readTimeout(60, TimeUnit.SECONDS)
    .addInterceptor { chain -> chain.proceed(chain.request().newBuilder().header("User-Agent", USER_AGENT).build()) }
    .build()

suspend fun download(url: String): ByteArray = withContext(Dispatchers.IO) {
    val request = try {
        Request.Builder().url(url).build()
    } catch (e: IllegalArgumentException) {
        throw AppError("That server address doesn't look right.")
    }
    val response = try {
        http.newCall(request).execute()
    } catch (e: Exception) {
        throw AppError("Request failed: ${e.message ?: e.javaClass.simpleName}")
    }
    response.use {
        if (it.code != 200) throw AppError("The server answered with HTTP ${it.code}.")
        try {
            it.body?.bytes() ?: ByteArray(0)
        } catch (e: Exception) {
            throw AppError("Request failed: ${e.message ?: e.javaClass.simpleName}")
        }
    }
}

/** Caches that can be thrown away (lists, guide). */
fun cacheRoot(): File = File(App.context.cacheDir, "UNITV")

/** FNV-1a: a stable hash for cache file names. */
fun fnv64(s: String): ULong {
    var h = 0xcbf29ce484222325uL
    for (b in s.toByteArray()) h = (h xor b.toUByte().toULong()) * 0x100000001b3uL
    return h
}

fun hex64(v: ULong): String = String.format(Locale.US, "%016x", v.toLong())

/** Server address and login, as used in API and stream URLs. */
data class Creds(val base: String, val user: String, val pass: String) {
    companion object {
        fun of(server: String, user: String, pass: String) = Creds(normalizeServer(server), user.trim(), pass.trim())
    }

    val isEmpty: Boolean get() = user.isEmpty() || base == "http://"

    /** Folder for this account's cached lists and guide. */
    val cacheDir: File get() = File(cacheRoot(), hex64(fnv64("$base|$user")))

    fun liveURL(id: String, format: String) = "$base/live/$user/$pass/$id.$format"
    fun movieURL(id: String, ext: String) = "$base/movie/$user/$pass/$id.${extOrDefault(ext)}"
    fun episodeURL(id: String, ext: String) = "$base/series/$user/$pass/$id.${extOrDefault(ext)}"

    /** A past programme of a channel the provider records. `start` is in the server's time, "YYYY-MM-DD:HH-MM". */
    fun catchupURL(id: String, start: String, minutes: Int) = "$base/timeshift/$user/$pass/${maxOf(minutes, 1)}/$start/$id.ts"

    val xmltvURL: String?
        get() = "$base/xmltv.php".toHttpUrlOrNull()?.newBuilder()
            ?.addQueryParameter("username", user)?.addQueryParameter("password", pass)?.build()?.toString()

    fun apiURL(action: String?, extra: List<Pair<String, String>> = emptyList()): String? {
        val b = "$base/player_api.php".toHttpUrlOrNull()?.newBuilder() ?: return null
        b.addQueryParameter("username", user).addQueryParameter("password", pass)
        if (action != null) b.addQueryParameter("action", action)
        for ((k, v) in extra) b.addQueryParameter(k, v)
        return b.build().toString()
    }

    /** The decoded JSON of an API call (JSONObject, JSONArray…). */
    suspend fun api(action: String?, extra: List<Pair<String, String>> = emptyList()): Any? =
        parseJson(apiData(action, extra))

    suspend fun apiData(action: String?, extra: List<Pair<String, String>> = emptyList()): ByteArray {
        val url = apiURL(action, extra) ?: throw AppError("That server address doesn't look right.")
        return download(url)
    }
}

fun parseJson(data: ByteArray): Any? = try {
    JSONTokener(String(data, Charsets.UTF_8)).nextValue()
} catch (e: Exception) {
    null
}

private fun extOrDefault(ext: String): String = ext.trim().ifEmpty { "mp4" }

data class Category(val id: String, val name: String, val count: Int = 0)

data class LiveStream(
    val id: String,
    val num: Int,
    /** As the provider writes it, e.g. "AR: MBC 1 ᴴᴰ". */
    val name: String,
    /** Without the country prefix and quality marks: "MBC 1". */
    val title: String,
    /** "HD", "4K", "RAW"... or empty. */
    val quality: String,
    val nameLC: String,
    val categoryID: String,
    val icon: String,
    /** Key into the TV guide. */
    val epgID: String,
    /** Days of past programmes the provider keeps (0 = no catch-up). */
    val archiveDays: Int,
    val added: Long,
)

data class Movie(
    val id: String, val title: String, val year: String, val nameLC: String, val categoryID: String,
    val poster: String, /** Out of 10 (0 = unknown). */ val rating: Double, val added: Long, val ext: String,
    val is4K: Boolean, val trailer: String,
)

data class Series(
    val id: String, val title: String, val year: String, val nameLC: String, val categoryID: String,
    val cover: String, val backdrop: String, val plot: String, val genre: String, val rating: Double,
    val lastModified: Long, val trailer: String,
)

class Catalog(
    val liveCategories: List<Category> = emptyList(),
    val movieCategories: List<Category> = emptyList(),
    val seriesCategories: List<Category> = emptyList(),
    val live: List<LiveStream> = emptyList(),
    val movies: List<Movie> = emptyList(),
    val series: List<Series> = emptyList(),
    val summary: String = "",
) {
    val liveIndex: Map<String, Int> = HashMap<String, Int>().also { m -> live.forEachIndexed { i, s -> m.putIfAbsent(s.id, i) } }
    val movieIndex: Map<String, Int> = HashMap<String, Int>().also { m -> movies.forEachIndexed { i, s -> m.putIfAbsent(s.id, i) } }
    val seriesIndex: Map<String, Int> = HashMap<String, Int>().also { m -> series.forEachIndexed { i, s -> m.putIfAbsent(s.id, i) } }

    fun live(id: String): LiveStream? = liveIndex[id]?.let { live[it] }
    fun movie(id: String): Movie? = movieIndex[id]?.let { movies[it] }
    fun series(id: String): Series? = seriesIndex[id]?.let { series[it] }
    fun liveCategory(id: String): String = liveCategories.firstOrNull { it.id == id }?.name ?: ""
    fun movieCategory(id: String): String = movieCategories.firstOrNull { it.id == id }?.name ?: ""

    companion object {
        /** Sorts the channels and fills in the category counts. */
        fun build(
            liveCategories: List<Category>, live: List<LiveStream>, movieCategories: List<Category>, movies: List<Movie>,
            seriesCategories: List<Category>, series: List<Series>, summary: (Int, Int, Int) -> String,
        ): Catalog {
            val sortedLive = live.sortedBy { it.num }
            return Catalog(
                count(liveCategories, sortedLive.map { it.categoryID }), count(movieCategories, movies.map { it.categoryID }),
                count(seriesCategories, series.map { it.categoryID }), sortedLive, movies, series,
                summary(sortedLive.size, movies.size, series.size),
            )
        }

        private fun count(cats: List<Category>, ids: List<String>): List<Category> {
            val n = ids.groupingBy { it }.eachCount()
            return cats.map { it.copy(count = n[it.id] ?: 0) }
        }
    }
}

/** Turns user input like "example.com:8080/", or a pasted "http://host/get.php?..." link, into "http://host:port". */
fun normalizeServer(input: String): String {
    var s = input.trim()
    for (marker in listOf("/player_api.php", "/get.php", "/live/")) {
        val i = s.indexOf(marker)
        if (i >= 0) s = s.substring(0, i)
    }
    s = s.trimEnd('/')
    return if (s.startsWith("http://") || s.startsWith("https://")) s else "http://$s"
}

// MARK: - JSON helpers

fun jsonString(v: Any?): String = when (v) {
    is String -> v.trim()
    is Int, is Long -> v.toString()
    is Double -> if (v == Math.floor(v) && !v.isInfinite() && Math.abs(v) < 1e15) v.toLong().toString() else v.toString()
    is Number -> v.toString()
    is Boolean -> if (v) "1" else "0"
    else -> ""
}

fun jsonDouble(v: Any?): Double = when (v) {
    is Number -> v.toDouble()
    is String -> v.trim().toDoubleOrNull() ?: 0.0
    else -> 0.0
}

fun jsonInt(v: Any?): Long = when (v) {
    is Number -> v.toLong()
    is String -> v.trim().toLongOrNull() ?: 0
    else -> 0
}

/** First non-empty string of a backdrop field (a list or a single string). */
fun firstPicture(v: Any?): String {
    if (v is JSONArray) {
        for (i in 0 until v.length()) jsonString(v.opt(i)).let { if (it.isNotEmpty()) return it }
        return ""
    }
    return jsonString(v)
}

private val spaces = Regex("\\s+")

fun cleanSpaces(s: String): String = s.split(spaces).filter { it.isNotEmpty() }.joinToString(" ")

fun objects(v: Any?): List<JSONObject> {
    if (v !is JSONArray) return emptyList()
    return (0 until v.length()).mapNotNull { v.opt(it) as? JSONObject }
}

// MARK: - Fetching the catalog

private val LISTS = listOf(
    "get_live_categories", "get_live_streams",
    "get_vod_categories", "get_vod_streams",
    "get_series_categories", "get_series",
)

/**
 * Logs in, then loads the six lists: from disk when they are recent (and
 * `force` is off), otherwise from the server. If the server can't be
 * reached, older lists on disk are used.
 */
suspend fun fetchCatalog(creds: Creds, force: Boolean): Catalog = withContext(Dispatchers.IO) {
    val dir = creds.cacheDir
    dir.mkdirs()
    var account = ""
    var offline = false
    try {
        account = login(creds)
    } catch (e: Exception) {
        val cached = LISTS.all { File(dir, "$it.json").exists() }
        if (!cached) throw e
        offline = true
    }
    val texts = coroutineScope {
        LISTS.map { action ->
            async {
                val file = File(dir, "$action.json")
                val fresh = file.exists() && System.currentTimeMillis() - file.lastModified() < CATALOG_MAX_AGE_MS
                if ((offline || (fresh && !force)) && file.exists()) {
                    file.readBytes()
                } else {
                    val data = creds.apiData(action)
                    runCatching { file.writeBytes(data) }
                    data
                }
            }
        }.awaitAll()
    }
    val arrays = texts.map { objects(parseJson(it)) }
    Catalog.build(
        parseCategories(arrays[0]), arrays[1].mapNotNull(::parseLive),
        parseCategories(arrays[2]), arrays[3].mapNotNull(::parseMovie),
        parseCategories(arrays[4]), arrays[5].mapNotNull(::parseSeries),
    ) { live, movies, series ->
        val counts = "${group(live)} channels · ${group(movies)} movies · ${group(series)} series"
        when {
            offline -> "Offline, showing saved lists · $counts"
            account.isEmpty() -> counts
            else -> "$counts · $account"
        }
    }
}

/** Checks the login; returns a short account note ("max 1 connection"). */
suspend fun login(creds: Creds): String {
    val info = creds.api(null) as? JSONObject
    val user = info?.opt("user_info") as? JSONObject
        ?: throw AppError("Server did not return account info. Is this an Xtream Codes server?")
    if (jsonString(user.opt("auth")) != "1") throw AppError("Login failed: check your username and password.")
    val status = jsonString(user.opt("status"))
    if (status.isNotEmpty() && status != "Active") throw AppError("Account $status.")
    return when (val n = jsonString(user.opt("max_connections"))) {
        "" -> ""
        "1" -> "max 1 connection"
        else -> "max $n connections"
    }
}

/** 31174 -> "31,174". */
fun group(n: Int): String = String.format(Locale.US, "%,d", n)

fun parseCategories(arr: List<JSONObject>): List<Category> =
    arr.map { Category(jsonString(it.opt("category_id")), cleanSpaces(jsonString(it.opt("category_name")))) }
        .filter { it.id.isNotEmpty() }

fun parseLive(s: JSONObject): LiveStream? {
    val id = jsonString(s.opt("stream_id"))
    if (id.isEmpty()) return null
    val name = cleanSpaces(jsonString(s.opt("name")))
    val (title, quality) = channelTitle(name)
    val archive = if (jsonInt(s.opt("tv_archive")) == 1L) maxOf(jsonInt(s.opt("tv_archive_duration")).toInt(), 1) else 0
    return LiveStream(
        id, maxOf(jsonInt(s.opt("num")).toInt(), 0), name, title, quality, name.lowercase(), jsonString(s.opt("category_id")),
        jsonString(s.opt("stream_icon")), jsonString(s.opt("epg_channel_id")), archive, jsonInt(s.opt("added")),
    )
}

fun parseMovie(s: JSONObject): Movie? {
    val id = jsonString(s.opt("stream_id"))
    if (id.isEmpty()) return null
    val name = cleanSpaces(jsonString(s.opt("name")))
    val (prefix, rest) = splitPrefix(name)
    val (title, year) = splitYear(rest)
    var rating = jsonDouble(s.opt("rating"))
    if (rating <= 0) rating = jsonDouble(s.opt("rating_5based")) * 2
    return Movie(
        id, title, year, name.lowercase(), jsonString(s.opt("category_id")), jsonString(s.opt("stream_icon")), rating,
        jsonInt(s.opt("added")), jsonString(s.opt("container_extension")),
        prefix.contains("4K") || name.contains("4K") || name.contains("UHD"), jsonString(s.opt("trailer")),
    )
}

fun parseSeries(s: JSONObject): Series? {
    val id = jsonString(s.opt("series_id"))
    if (id.isEmpty()) return null
    val name = cleanSpaces(jsonString(s.opt("name")))
    val (_, rest) = splitPrefix(name)
    var (title, year) = splitYear(rest)
    if (year.isEmpty()) year = jsonString(s.opt("releaseDate")).take(4)
    var rating = jsonDouble(s.opt("rating"))
    if (rating <= 0) rating = jsonDouble(s.opt("rating_5based")) * 2
    return Series(
        id, title, year, name.lowercase(), jsonString(s.opt("category_id")), jsonString(s.opt("cover")),
        firstPicture(s.opt("backdrop_path")), jsonString(s.opt("plot")), jsonString(s.opt("genre")), rating,
        jsonInt(s.opt("last_modified")), jsonString(s.opt("youtube_trailer")),
    )
}

// MARK: - Names

/** "AR-EG: Name" -> ("AR-EG", "Name"). Only short, uppercase prefixes count. */
fun splitPrefix(name: String): Pair<String, String> {
    val i = name.indexOf(": ")
    if (i < 0) return "" to name
    val prefix = name.substring(0, i)
    val isTag = prefix.isNotEmpty() && prefix.length <= 10 &&
        prefix.all { (it.code < 128 && (it.isUpperCase() || it.isDigit())) || it in "-|_ " }
    return if (isTag) prefix to name.substring(i + 2).trim() else "" to name
}

/** "Salt (2010)" -> ("Salt", "2010"). */
fun splitYear(s: String): Pair<String, String> {
    if (s.length < 6) return s to ""
    for (i in s.length - 6 downTo 0) {
        if (s[i] != '(' || s[i + 5] != ')') continue
        val digits = s.substring(i + 1, i + 5)
        if (!digits.all { it in '0'..'9' }) continue
        if (digits.startsWith("19") || digits.startsWith("20")) {
            return cleanSpaces(s.substring(0, i) + " " + s.substring(i + 6)) to digits
        }
    }
    return s to ""
}

/** Small capital / superscript letters providers use for quality marks. */
private val SUPER_LETTERS: Map<Char, Char> = mapOf(
    'ᴬ' to 'A', 'ᴮ' to 'B', 'ᴰ' to 'D', 'ᴱ' to 'E', 'ᴳ' to 'G', 'ᴴ' to 'H', 'ᴵ' to 'I', 'ᴶ' to 'J',
    'ᴷ' to 'K', 'ᴸ' to 'L', 'ᴹ' to 'M', 'ᴺ' to 'N', 'ᴼ' to 'O', 'ᴾ' to 'P', 'ᴿ' to 'R', 'ᵀ' to 'T',
    'ᵁ' to 'U', 'ⱽ' to 'V', 'ᵂ' to 'W', 'ˢ' to 'S', 'ᶠ' to 'F', 'ᶜ' to 'C', 'ˣ' to 'X', 'ʸ' to 'Y',
    '⁰' to '0', '¹' to '1', '²' to '2', '³' to '3', '⁴' to '4', '⁵' to '5', '⁶' to '6', '⁷' to '7',
    '⁸' to '8', '⁹' to '9', 'ᵖ' to 'P', 'ˡ' to 'L', 'ʰ' to 'H', 'ᵈ' to 'D', 'ᵏ' to 'K',
)

private val TRAILING = setOf("HD", "FHD", "UHD", "4K", "SD", "HEVC", "H265", "RAW", "LQ", "60FPS")

/** "AR: MBC 1 ᴴᴰ" -> ("MBC 1", "HD"). Quality marks are the superscript words and trailing HD / FHD / 4K style words. */
fun channelTitle(name: String): Pair<String, String> {
    val (_, rest) = splitPrefix(name)
    val words = mutableListOf<String>()
    val marks = mutableListOf<String>()
    for (word in rest.split(spaces).filter { it.isNotEmpty() }) {
        val sup = word.mapNotNull { SUPER_LETTERS[it] }.joinToString("")
        if (sup.isNotEmpty() && sup.length * 2 >= word.length) {
            marks.add(sup)
        } else {
            words.add(word.filter { SUPER_LETTERS[it] == null })
        }
    }
    while (words.isNotEmpty() && words.last().uppercase() in TRAILING) {
        marks.add(words.removeAt(words.size - 1).uppercase())
    }
    val quality = mutableListOf<String>()
    for (m in marks) {
        val q = when {
            "4K" in m || "UHD" in m -> "4K"
            "FHD" in m -> "FHD"
            "HD" in m -> "HD"
            "SD" in m || "LQ" in m -> "SD"
            "RAW" in m -> "RAW"
            else -> continue
        }
        if (q !in quality) quality.add(q)
    }
    val title = words.joinToString(" ")
    return (if (title.isBlank()) rest else title) to quality.joinToString(" · ")
}

// MARK: - Movie and series details

data class VodInfo(
    val plot: String = "", val genre: String = "", val durationSecs: Int = 0, val backdrop: String = "",
    val trailer: String = "", val cast: String = "", val ext: String = "",
)

suspend fun fetchVodInfo(creds: Creds, id: String): VodInfo {
    val v = creds.api("get_vod_info", listOf("vod_id" to id)) as? JSONObject ?: JSONObject()
    val info = v.opt("info") as? JSONObject ?: JSONObject()
    var duration = jsonInt(info.opt("duration_secs")).toInt()
    if (duration == 0) duration = jsonInt(info.opt("episode_run_time")).toInt() * 60
    val plot = jsonString(info.opt("plot"))
    val cast = jsonString(info.opt("cast"))
    return VodInfo(
        plot.ifEmpty { jsonString(info.opt("description")) }, jsonString(info.opt("genre")), duration,
        firstPicture(info.opt("backdrop_path")), jsonString(info.opt("youtube_trailer")),
        cast.ifEmpty { jsonString(info.opt("actors")) },
        jsonString((v.opt("movie_data") as? JSONObject)?.opt("container_extension")),
    )
}

data class Episode(
    val id: String, val season: Int, val num: Int, val title: String, val ext: String, val durationSecs: Int,
    val plot: String, val image: String,
)

data class SeriesInfo(
    /** Seasons in order, each with its episodes in order. */
    val seasons: List<Pair<Int, List<Episode>>> = emptyList(),
) {
    private val all: List<Episode> get() = seasons.flatMap { it.second }

    fun episode(id: String): Episode? = all.firstOrNull { it.id == id }
    fun first(): Episode? = all.firstOrNull()

    /** The episode after `id`, moving on to the next season. */
    fun next(after: String): Episode? {
        val list = all
        val i = list.indexOfFirst { it.id == after }
        return if (i >= 0 && i + 1 < list.size) list[i + 1] else null
    }

    /** The episode before `id`, going back into the previous season. */
    fun before(id: String): Episode? {
        val list = all
        val i = list.indexOfFirst { it.id == id }
        return if (i > 0) list[i - 1] else null
    }
}

suspend fun fetchSeriesInfo(creds: Creds, id: String): SeriesInfo =
    parseSeriesInfo(creds.api("get_series_info", listOf("series_id" to id)) as? JSONObject ?: JSONObject())

fun parseSeriesInfo(v: JSONObject): SeriesInfo {
    val seasons = mutableListOf<Pair<Int, List<Episode>>>()
    fun add(season: Int, list: List<JSONObject>) {
        val eps = list.mapNotNull { e ->
            val id = jsonString(e.opt("id"))
            if (id.isEmpty()) return@mapNotNull null
            val info = e.opt("info") as? JSONObject ?: JSONObject()
            val num = maxOf(jsonInt(e.opt("episode_num")).toInt(), 0)
            Episode(
                id, maxOf(jsonInt(e.opt("season")).toInt(), 0), num, episodeTitle(jsonString(e.opt("title")), num),
                jsonString(e.opt("container_extension")), maxOf(jsonInt(info.opt("duration_secs")).toInt(), 0),
                jsonString(info.opt("plot")), jsonString(info.opt("movie_image")),
            )
        }.sortedBy { it.num }.map { if (it.season == 0) it.copy(season = season) else it }
        if (eps.isNotEmpty()) seasons.add(season to eps)
    }
    when (val episodes = v.opt("episodes")) {
        is JSONObject -> for (k in episodes.keys()) add(k.trim().toIntOrNull() ?: 0, objects(episodes.opt(k)))
        // Some servers send a list of seasons, each a list of episodes.
        is JSONArray -> for (i in 0 until episodes.length()) {
            val list = objects(episodes.opt(i))
            val s = list.firstOrNull()?.let { jsonInt(it.opt("season")).toInt() } ?: 0
            add(if (s > 0) s else i + 1, list)
        }
    }
    return SeriesInfo(seasons.sortedBy { it.first })
}

/** "Show (2016) - S01E01 - Frightened Corpse" -> "Frightened Corpse". */
fun episodeTitle(raw: String, num: Int): String {
    val parts = raw.split(" - ")
    val i = parts.indexOfFirst { isEpisodeCode(it.trim()) }
    if (i >= 0) {
        val rest = parts.drop(i + 1).joinToString(" - ").trim()
        return rest.ifEmpty { "Episode $num" }
    }
    return raw.trim().ifEmpty { "Episode $num" }
}

private fun isEpisodeCode(s: String): Boolean {
    val b = s.uppercase()
    return b.length >= 4 && b[0] == 'S' && 'E' in b && b[1].isDigit()
}
