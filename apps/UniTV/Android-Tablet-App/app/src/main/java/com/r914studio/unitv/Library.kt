package com.r914studio.unitv

// What the viewer keeps between runs: settings (login, favourite channels,
// layout, picture), and the library (favourite movies and series, watch
// progress). Same files and keys as the iPad and Windows apps.

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.File

/** Watched this much (of the duration) or more counts as finished. */
const val FINISHED_FRACTION = 0.94
/** Less than this many seconds in doesn't count as started. */
private const val STARTED_SECS = 60.0

val json = Json {
    ignoreUnknownKeys = true
    coerceInputValues = true
    encodeDefaults = true
    prettyPrint = true
}

fun appSupportFile(name: String): File {
    val dir = File(App.context.filesDir, "UNITV")
    dir.mkdirs()
    return File(dir, name)
}

/** Writes through a temporary file, so a crash never leaves half a file. */
fun writeAtomically(file: File, text: String) {
    runCatching {
        val tmp = File(file.parentFile, file.name + ".tmp")
        tmp.writeText(text)
        if (!tmp.renameTo(file)) {
            file.delete()
            tmp.renameTo(file)
        }
    }
}

/** A Quick Access entry: a channel of the provider, or a stream URL. */
@Serializable
data class Channel(
    val name: String,
    /** Xtream stream id (used when `customURL` is empty). */
    @SerialName("stream_id") val streamID: String = "",
    /** Optional full stream URL that overrides the Xtream id. */
    @SerialName("custom_url") val customURL: String = "",
) {
    val id: String get() = if (customURL.isEmpty()) "live:$streamID" else "url:$customURL"
}

@Serializable
data class Settings(
    val server: String = "",
    val username: String = "",
    val password: String = "",
    /** "ts" or "m3u8". */
    @SerialName("stream_format") val streamFormat: String = "ts",
    val volume: Double = 80.0,
    val muted: Boolean = false,
    val channels: List<Channel> = emptyList(),
    /** Live category ids in the order they were dragged into. */
    @SerialName("live_category_order") val liveCategoryOrder: List<String> = emptyList(),
    /** Picture settings for everything that plays. */
    val picture: Picture = Picture(),
) {
    val creds: Creds get() = Creds.of(server, username, password)
    val hasCredentials: Boolean get() = server.isNotBlank() && username.isNotBlank()

    fun streamURL(ch: Channel): String {
        val custom = ch.customURL.trim()
        return custom.ifEmpty { creds.liveURL(ch.streamID.trim(), streamFormat) }
    }

    fun save() = writeAtomically(appSupportFile("config.json"), json.encodeToString(serializer(), this))

    companion object {
        fun decode(text: String): Settings {
            val s = json.decodeFromString(serializer(), text)
            return if (s.streamFormat != "m3u8") s.copy(streamFormat = "ts") else s
        }

        fun load(): Settings = runCatching { decode(appSupportFile("config.json").readText()) }.getOrDefault(Settings())
    }
}

@Serializable
data class WatchProgress(
    val pos: Double,
    val dur: Double,
    /** When it was last watched (Unix seconds). */
    val at: Long,
    val title: String,
    /** Wide picture for the Continue watching row (backdrop, else poster). */
    val image: String = "",
    /** Episodes: the series they belong to. */
    val series: String = "",
) {
    val fraction: Double get() = if (dur > 0) (pos / dur).coerceIn(0.0, 1.0) else 0.0
    val finished: Boolean get() = dur > 0 && pos >= dur * FINISHED_FRACTION
    /** Started and not finished: worth resuming. */
    val resumable: Boolean get() = pos >= STARTED_SECS && !finished
}

fun movieKey(id: String) = "m:$id"
fun episodeKey(id: String) = "e:$id"

@Serializable
data class Library(
    @SerialName("fav_movies") val favMovies: List<String> = emptyList(),
    @SerialName("fav_series") val favSeries: List<String> = emptyList(),
    /** By `movieKey` / `episodeKey`. */
    val progress: Map<String, WatchProgress> = emptyMap(),
    /** Series id -> the episode id watched most recently. */
    @SerialName("last_episode") val lastEpisode: Map<String, String> = emptyMap(),
) {
    fun save() = writeAtomically(appSupportFile("library.json"), json.encodeToString(serializer(), this))

    fun isFavMovie(id: String) = id in favMovies
    fun isFavSeries(id: String) = id in favSeries
    fun toggleFavMovie(id: String) = copy(favMovies = toggle(favMovies, id))
    fun toggleFavSeries(id: String) = copy(favSeries = toggle(favSeries, id))

    /** Movies started and not finished, most recent first. */
    /** Series whose last-watched episode is started and not finished: series id, episode id, progress; most recent first. */
    fun continueSeries(): List<Triple<String, String, WatchProgress>> =
        lastEpisode.mapNotNull { (s, e) -> progress[episodeKey(e)]?.takeIf { it.resumable }?.let { Triple(s, e, it) } }
            .sortedByDescending { it.third.at }

    fun continueMovies(): List<Pair<String, WatchProgress>> =
        progress.filter { it.key.startsWith("m:") && it.value.resumable }
            .map { it.key.drop(2) to it.value }
            .sortedByDescending { it.second.at }

    companion object {
        fun load(): Library = runCatching {
            json.decodeFromString(serializer(), appSupportFile("library.json").readText())
        }.getOrDefault(Library())

        private fun toggle(list: List<String>, id: String) = if (id in list) list - id else list + id
    }
}
