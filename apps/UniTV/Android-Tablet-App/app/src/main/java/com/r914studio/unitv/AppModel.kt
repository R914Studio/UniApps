package com.r914studio.unitv

// The app's state and logic: lists, what's playing, favourites, watch
// progress. Port of the iPad app's AppModel.swift.

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

enum class Tab(val label: String) {
    Quick("Quick Access"), Live("Live"), Movies("Movies"), Series("Series"), Downloads("Downloads")
}

/** What is playing. */
sealed class Media {
    /** A channel of the provider's list. */
    data class Live(val id: String) : Media()
    /** A Quick Access entry with its own stream URL. */
    data object Custom : Media()
    /** A past programme of a channel. */
    data class Catchup(val id: String) : Media()
    data class Movie(val id: String) : Media()
    data class Episode(val series: String, val id: String) : Media()

    /** Has a length and ends (movies, episodes, recordings). */
    val isVod: Boolean get() = this is Catchup || this is Movie || this is Episode

    /** Key of its watch position in the library. */
    val progressKey: String?
        get() = when (this) {
            is Movie -> movieKey(id)
            is Episode -> episodeKey(id)
            else -> null
        }
}

data class NowPlaying(
    val media: Media,
    val title: String,
    /** Under the title in the player: channel group, or series and episode. */
    val subtitle: String = "",
    val url: String,
    /** Picture kept with the watch position (Continue watching). */
    val image: String = "",
    /** Started from Quick Access: next / previous move through it. */
    val quick: Boolean = false,
    /** The preview of the Live tab (stops when leaving the tab). */
    val preview: Boolean = false,
    /** Seconds in to start at (resuming, reconnecting). */
    val startSecs: Double = 0.0,
)

sealed class Filter {
    data object All : Filter()
    data object Favourites : Filter()
    data class Category(val id: String) : Filter()
}

enum class LiveSort(val label: String) { Number("Number"), Name("Name"), Added("Newest") }

enum class VodSort(val label: String) {
    Added("Recently added"), Name("Name"), Rating("Rating"), Year("Year");
    val next: VodSort get() = entries[(ordinal + 1) % entries.size]
}

/** Seconds jumped by the rewind / forward buttons. */
const val SKIP_SECS = 30.0
/** Within this many seconds of the newest buffered moment counts as live. */
const val LIVE_SLACK_SECS = 4.0
/** Timeshift window for live channels (kept in memory). */
const val TIMESHIFT_SECS = 30.0 * 60
private const val RECONNECT_DELAY_MS = 5_000L

class AppModel(private val context: Context) {
    private val scope = MainScope()
    val player = MpvPlayer(context)
    val downloads = Downloads()

    private val settingsState = mutableStateOf(Settings.load())
    var settings: Settings
        get() = settingsState.value
        set(v) {
            val old = settingsState.value
            settingsState.value = v
            v.save()
            if (v.channels != old.channels) dataGen++
            if (v.picture != old.picture) player.setPicture(v.picture)
        }

    private val libraryState = mutableStateOf(Library.load())
    var library: Library
        get() = libraryState.value
        set(v) {
            val old = libraryState.value
            libraryState.value = v
            v.save()
            if (v.favMovies != old.favMovies || v.favSeries != old.favSeries) dataGen++
        }

    var catalog by mutableStateOf<Catalog?>(null)
        private set
    var guide by mutableStateOf<Guide?>(null)
        private set
    var loading by mutableStateOf(false)
        private set
    var status by mutableStateOf("")

    private val tabState = mutableStateOf(Tab.Quick)
    var tab: Tab
        get() = tabState.value
        set(v) {
            val old = tabState.value
            tabState.value = v
            if (old != v && now?.preview == true) stop()
            playerPage = false
        }

    /** The big player over the current tab. */
    var playerPage by mutableStateOf(false)
    var fullscreen by mutableStateOf(false)
    /** The app is shown as a picture-in-picture window. */
    var inPip by mutableStateOf(false)
    val search = mutableStateMapOf<Tab, String>()
    var showSettings by mutableStateOf(false)
    var now by mutableStateOf<NowPlaying?>(null)
        private set
    var reconnecting by mutableStateOf(false)
        private set
    val vodInfo = mutableStateMapOf<String, VodInfo>()
    val seriesInfo = mutableStateMapOf<String, SeriesInfo>()

    // Tab state
    var liveFilter by mutableStateOf<Filter>(Filter.All)
    var liveSort by mutableStateOf(LiveSort.Number)
    var liveSelected by mutableStateOf<String?>(null)
    var liveGuide by mutableStateOf(false)
    var liveCatchup by mutableStateOf(false)
    var movieFilter by mutableStateOf<Filter>(Filter.All)
    var movieSort by mutableStateOf(VodSort.Added)
    private var movieSelectedState by mutableStateOf<String?>(null)
    /** The movie picked from the posters; it goes first in the banner. */
    var movieSelected: String?
        get() = movieSelectedState
        set(v) {
            // Picking (or playing) a movie always turns the banner back to it, even if it was already picked.
            movieBanner = 0
            movieSelectedState = v
        }
    /** The page each banner shows (Movies, Series). */
    var movieBanner by mutableIntStateOf(0)
    private var seriesBannerState by mutableIntStateOf(0)
    var seriesBanner: Int
        get() = seriesBannerState
        set(v) {
            if (v != seriesBannerState) seriesSeason = null
            seriesBannerState = v
        }
    /** The search bar is open under the header. */
    var searchOpen by mutableStateOf(false)
    var seriesFilter by mutableStateOf<Filter>(Filter.All)
    var seriesSort by mutableStateOf(VodSort.Added)
    private var seriesSelectedState by mutableStateOf<String?>(null)
    /** The series picked from the posters; it goes first in the banner. */
    var seriesSelected: String?
        get() = seriesSelectedState
        set(v) {
            // Picking (or playing) a series always turns the banner back to it, even if it was already picked.
            if (v != seriesSelectedState) seriesSeason = null
            seriesBannerState = 0
            seriesSelectedState = v
        }
    var seriesSeason by mutableStateOf<Int?>(null)
    var quickEditing by mutableStateOf(false)
    /** The Picture panel is open (full screen keeps its controls up meanwhile). */
    var pictureOpen by mutableStateOf(false)

    /** Opens picture-in-picture (set by the activity). */
    var enterPip: (() -> Unit)? = null

    /** Bumped whenever the lists' inputs change (catalog, favourites). */
    private var dataGen by mutableStateOf(0)
    private val listCache = HashMap<String, Pair<String, List<Int>>>()
    private var reconnectJob: Job? = null
    private val infoLoading = HashSet<String>()

    val creds: Creds get() = settings.creds

    init {
        player.onExit = { playerExited(it) }
        player.setPicture(settings.picture)
        scope.launch {
            while (true) {
                delay(3000)
                noteProgress()
            }
        }
        // The background service follows what plays and downloads.
        downloads.onActivityChanged = { keepAlive() }
        scope.launch {
            snapshotFlow { player.isPlaying to now?.title }.collect { keepAlive() }
        }
        if (settings.hasCredentials) {
            reload(force = false)
        } else {
            status = "Enter your IPTV server details to get started."
            showSettings = true
        }
    }

    private fun keepAlive() {
        KeepAliveService.update(context, if (player.isPlaying || reconnecting) now?.title else null, downloads.active)
    }

    // MARK: Data

    /** Made-up lists for trying the app without an IPTV account (Demo.kt). Nothing is saved. */
    fun loadDemo(screen: String?) {
        val cat = Demo.catalog()
        catalog = cat
        guide = Demo.guide()
        for (s in cat.series) seriesInfo[s.id] = Demo.seriesInfo()
        status = cat.summary
        showSettings = false
        dataGen++
        when (screen) {
            "movies" -> tab = Tab.Movies
            "series" -> tab = Tab.Series
            "search" -> {
                tab = Tab.Movies
                searchOpen = true
                search[Tab.Movies] = "the"
            }
        }
    }

    /** The load in progress (a newer one replaces it). */
    private var loadJob: Job? = null
    /** Bumped when the IPTV account changes: answers for an older account are dropped. */
    private var accountGen = 0

    fun reload(force: Boolean) {
        if (!settings.hasCredentials) return
        loadJob?.cancel()
        loading = true
        status = if (force) "Reloading lists…" else "Connecting…"
        val creds = this.creds
        val gen = accountGen
        loadJob = scope.launch {
            try {
                val cat = withContext(Dispatchers.Default) { fetchCatalog(creds, force) }
                if (gen != accountGen) return@launch
                catalog = cat
                status = cat.summary
                dataGen++
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                if (gen != accountGen) return@launch
                status = e.message ?: "Could not connect."
            }
            loading = false
            runCatching { withContext(Dispatchers.Default) { fetchGuide(creds, force) } }.getOrNull()?.let { if (gen == accountGen) guide = it }
        }
    }

    /**
     * A new IPTV account: everything from the old one goes (what plays, the
     * lists, the guide, details, picks, filters and searches), then its lists load.
     */
    fun switchAccount() {
        accountGen++
        loadJob?.cancel()
        stop()
        catalog = null
        guide = null
        vodInfo.clear()
        seriesInfo.clear()
        infoLoading.clear()
        liveSelected = null
        liveFilter = Filter.All
        liveGuide = false
        liveCatchup = false
        movieFilter = Filter.All
        movieSelected = null
        seriesFilter = Filter.All
        seriesSelected = null
        seriesSeason = null
        search.clear()
        searchOpen = false
        playerPage = false
        listCache.clear()
        dataGen++
        loading = false
        reload(force = true)
    }

    /** Movie details (plot, backdrop…), loading them if needed. */
    fun vodInfo(id: String): VodInfo? {
        vodInfo[id]?.let { return it }
        if (!infoLoading.add("m$id")) return null
        val creds = this.creds
        val gen = accountGen
        scope.launch {
            runCatching { fetchVodInfo(creds, id) }.getOrNull()?.let { if (gen == accountGen) vodInfo[id] = it }
            infoLoading.remove("m$id")
        }
        return null
    }

    /** Seasons and episodes of a series, loading them if needed. */
    fun seriesInfo(id: String): SeriesInfo? {
        seriesInfo[id]?.let { return it }
        if (!infoLoading.add("s$id")) return null
        val creds = this.creds
        val gen = accountGen
        scope.launch {
            runCatching { fetchSeriesInfo(creds, id) }.getOrNull()?.let { if (gen == accountGen) seriesInfo[id] = it }
            infoLoading.remove("s$id")
        }
        return null
    }

    // MARK: Lists

    /** The Movies banner: the picked movie, then those new this week. */
    val movieBannerItems: List<Int>
        get() {
            val cat = catalog ?: return emptyList()
            return cached("movieBanner", movieSelected ?: "") {
                bannerIndexes(movieSelected?.let { cat.movieIndex[it] }, cat.movies.map { it.added })
            }
        }

    /** The Series banner: the picked series, then those with new episodes. */
    val seriesBannerItems: List<Int>
        get() {
            val cat = catalog ?: return emptyList()
            return cached("seriesBanner", seriesSelected ?: "") {
                bannerIndexes(seriesSelected?.let { cat.seriesIndex[it] }, cat.series.map { it.lastModified })
            }
        }

    /** The series the Series banner shows now (its seasons are listed under it). */
    val seriesInBanner: Series?
        get() {
            val cat = catalog ?: return null
            val items = seriesBannerItems
            return if (items.isEmpty()) null else cat.series[items[seriesBanner.coerceIn(0, items.size - 1)]]
        }

    /** What the search bar says while empty. */
    val searchHint: String
        get() {
            val c = catalog ?: return "Search"
            return when (tab) {
                Tab.Quick -> "Search quick access"
                Tab.Live -> "Search ${group(c.live.size)} channels"
                Tab.Movies -> "Search ${group(c.movies.size)} movies"
                Tab.Series -> "Search ${group(c.series.size)} series"
                Tab.Downloads -> "Search downloads"
            }
        }

    /** Closes the search bar and clears what was searched. */
    fun closeSearch() {
        search[tab] = ""
        searchOpen = false
    }

    private fun cached(name: String, key: String, build: () -> List<Int>): List<Int> {
        val full = "$key|$dataGen"
        listCache[name]?.let { if (it.first == full) return it.second }
        val items = build()
        listCache[name] = full to items
        return items
    }

    /** Provider live categories with channels, in the viewer's order. */
    val orderedLiveCategories: List<Category>
        get() {
            val cat = catalog ?: return emptyList()
            val rank = HashMap<String, Int>()
            settings.liveCategoryOrder.forEachIndexed { i, id -> rank.putIfAbsent(id, i) }
            return cat.liveCategories.filter { it.count > 0 }.withIndex()
                .sortedWith(compareBy({ rank[it.value.id] ?: Int.MAX_VALUE }, { it.index }))
                .map { it.value }
        }

    fun moveLiveCategory(from: Int, to: Int) {
        val ids = orderedLiveCategories.map { it.id }.toMutableList()
        if (from !in ids.indices || to !in ids.indices) return
        ids.add(to, ids.removeAt(from))
        settings = settings.copy(liveCategoryOrder = ids)
    }

    private fun query(tab: Tab) = (search[tab] ?: "").trim().lowercase()

    /** The Live tab's channels (indices into catalog.live), filtered and sorted. */
    val liveItems: List<Int>
        get() {
            val cat = catalog ?: return emptyList()
            val q = query(Tab.Live)
            val filter = liveFilter
            val sort = liveSort
            return cached("live", "$filter|$q|$sort") {
                var items: List<Int> = if (q.isNotEmpty()) {
                    cat.live.indices.filter { q in cat.live[it].nameLC }
                } else when (filter) {
                    Filter.All -> cat.live.indices.toList()
                    Filter.Favourites -> settings.channels.filter { it.customURL.isEmpty() }.mapNotNull { cat.liveIndex[it.streamID] }
                    is Filter.Category -> cat.live.indices.filter { cat.live[it].categoryID == filter.id }
                }
                items = when (sort) {
                    LiveSort.Number -> if (filter == Filter.Favourites && q.isEmpty()) items else items.sortedBy { cat.live[it].num }
                    LiveSort.Name -> items.sortedWith { a, b -> cat.live[a].title.compareTo(cat.live[b].title, ignoreCase = true) }
                    LiveSort.Added -> items.sortedByDescending { cat.live[it].added }
                }
                items
            }
        }

    val movieItems: List<Int>
        get() {
            val cat = catalog ?: return emptyList()
            val q = query(Tab.Movies)
            val filter = movieFilter
            val sort = movieSort
            return cached("movies", "$filter|$q|$sort") {
                val items: List<Int> = if (q.isNotEmpty()) {
                    cat.movies.indices.filter { q in cat.movies[it].nameLC }
                } else when (filter) {
                    Filter.All -> cat.movies.indices.toList()
                    Filter.Favourites -> library.favMovies.mapNotNull { cat.movieIndex[it] }
                    is Filter.Category -> cat.movies.indices.filter { cat.movies[it].categoryID == filter.id }
                }
                val m = cat.movies
                when (sort) {
                    VodSort.Added -> items.sortedByDescending { m[it].added }
                    VodSort.Name -> items.sortedWith { a, b -> m[a].title.compareTo(m[b].title, ignoreCase = true) }
                    VodSort.Rating -> items.sortedByDescending { m[it].rating }
                    VodSort.Year -> items.sortedWith(compareByDescending<Int> { m[it].year }.thenByDescending { m[it].added })
                }
            }
        }

    val seriesItems: List<Int>
        get() {
            val cat = catalog ?: return emptyList()
            val q = query(Tab.Series)
            val filter = seriesFilter
            val sort = seriesSort
            return cached("series", "$filter|$q|$sort") {
                val items: List<Int> = if (q.isNotEmpty()) {
                    cat.series.indices.filter { q in cat.series[it].nameLC }
                } else when (filter) {
                    Filter.All -> cat.series.indices.toList()
                    Filter.Favourites -> library.favSeries.mapNotNull { cat.seriesIndex[it] }
                    is Filter.Category -> cat.series.indices.filter { cat.series[it].categoryID == filter.id }
                }
                val s = cat.series
                when (sort) {
                    VodSort.Added -> items.sortedByDescending { s[it].lastModified }
                    VodSort.Name -> items.sortedWith { a, b -> s[a].title.compareTo(s[b].title, ignoreCase = true) }
                    VodSort.Rating -> items.sortedByDescending { s[it].rating }
                    VodSort.Year -> items.sortedByDescending { s[it].year }
                }
            }
        }

    // MARK: Quick Access

    fun quickIndex(id: String): Int? =
        settings.channels.indexOfFirst { it.customURL.isEmpty() && it.streamID == id }.takeIf { it >= 0 }

    fun toggleQuick(id: String) {
        val i = quickIndex(id)
        settings = if (i != null) {
            settings.copy(channels = settings.channels.filterIndexed { k, _ -> k != i })
        } else {
            settings.copy(channels = settings.channels + Channel(catalog?.live(id)?.name ?: id, streamID = id))
        }
    }

    fun setChannels(channels: List<Channel>) {
        settings = settings.copy(channels = channels)
    }

    /** The Quick Access entry of what is playing, if it is one. */
    val quickPlaying: Int?
        get() {
            val n = now ?: return null
            return when (val m = n.media) {
                is Media.Live -> quickIndex(m.id)
                Media.Custom -> settings.channels.indexOfFirst { it.customURL.isNotEmpty() && it.customURL == n.url }.takeIf { it >= 0 }
                else -> null
            }
        }

    // MARK: Playback

    val isPlaying: Boolean get() = player.isPlaying

    fun play(np: NowPlaying) {
        noteProgress()
        reconnectJob?.cancel()
        reconnecting = false
        val opts = PlayOpts(settings.volume, settings.muted, TIMESHIFT_SECS, np.media.isVod, np.startSecs)
        // One connection: downloads wait while something plays online.
        if (np.url.startsWith("/")) downloads.releaseAfterPlayback() else downloads.holdForPlayback()
        player.play(np.url, np.title, opts)
        status = "Playing ${np.title}"
        val media = np.media
        if (media is Media.Episode) library = library.copy(lastEpisode = library.lastEpisode + (media.series to media.id))
        now = np
    }

    fun playChannel(index: Int) {
        val ch = settings.channels.getOrNull(index) ?: return
        val live = catalog?.live(ch.streamID)
        play(
            NowPlaying(
                media = if (ch.customURL.isEmpty()) Media.Live(ch.streamID) else Media.Custom, title = ch.name,
                subtitle = live?.let { catalog!!.liveCategory(it.categoryID) } ?: "", url = settings.streamURL(ch),
                image = live?.icon ?: "", quick = true,
            )
        )
    }

    fun playLive(id: String, preview: Boolean) {
        val cat = catalog ?: return
        val s = cat.live(id) ?: return
        play(NowPlaying(Media.Live(id), s.name, cat.liveCategory(s.categoryID), creds.liveURL(id, settings.streamFormat), s.icon, preview = preview))
    }

    /** Watch channel `id` in the big player. */
    fun watchLive(id: String, show: Boolean = true) {
        liveSelected = id
        if (now?.media == Media.Live(id) && isPlaying) now = now?.copy(preview = false) else playLive(id, preview = false)
        if (show) fullscreen = true
    }

    fun playCatchup(id: String, prog: Programme, show: Boolean = true) {
        val s = catalog?.live(id) ?: return
        play(
            NowPlaying(
                Media.Catchup(id), prog.title, "${s.title} · ${dayLabel(prog.start)} ${clock(prog.start)}",
                creds.catchupURL(id, prog.startServer, prog.minutes), s.icon,
            )
        )
        if (show) fullscreen = true
    }

    fun playMovie(id: String, fromStart: Boolean = false, show: Boolean = true) {
        val cat = catalog ?: return
        val m = cat.movie(id) ?: return
        val info = vodInfo[id]
        var start = 0.0
        if (!fromStart) library.progress[movieKey(id)]?.let { if (it.resumable) start = it.pos - 5 }
        // The Movies banner follows whatever movie plays (Continue watching, next/previous).
        movieSelected = id
        val ext = info?.ext?.ifEmpty { null } ?: m.ext
        val image = info?.backdrop?.ifEmpty { null } ?: m.poster
        play(
            NowPlaying(
                Media.Movie(id), m.title, listOf(m.year, cat.movieCategory(m.categoryID)).filter { it.isNotEmpty() }.joinToString(" · "),
                downloads.localFile(movieKey(id))?.path ?: creds.movieURL(id, ext), image, startSecs = start,
            )
        )
        if (show) fullscreen = true
    }

    fun playEpisode(series: String, ep: Episode, fromStart: Boolean = false, show: Boolean = true) {
        val s = catalog?.series(series) ?: return
        var start = 0.0
        if (!fromStart) library.progress[episodeKey(ep.id)]?.let { if (it.resumable) start = it.pos - 5 }
        // The Series banner follows whatever series plays (as Movies does).
        seriesSelected = series
        play(
            NowPlaying(
                Media.Episode(series, ep.id), "${s.title} · S${ep.season} E${ep.num}", ep.title,
                downloads.localFile(episodeKey(ep.id))?.path ?: creds.episodeURL(ep.id, ep.ext),
                s.backdrop.ifEmpty { s.cover }, startSecs = start,
            )
        )
        if (show) fullscreen = true
    }

    /** Plays a download from the tablet (works offline, without the lists). */
    fun playDownload(item: DownloadItem, fromStart: Boolean = false, show: Boolean = true) {
        val file = downloads.localFile(item.id) ?: return
        var start = 0.0
        if (!fromStart) library.progress[item.id]?.let { if (it.resumable) start = it.pos - 5 }
        val media = if (item.kind == DownloadKind.movie) Media.Movie(item.mediaID) else Media.Episode(item.seriesID, item.mediaID)
        val title = if (item.kind == DownloadKind.movie) item.title else "${item.seriesTitle} · S${item.season} E${item.episode}"
        play(NowPlaying(media, title, item.subtitle, file.path, item.image, startSecs = start))
        if (show) fullscreen = true
    }

    fun downloadMovie(id: String) {
        val cat = catalog ?: return
        val m = cat.movie(id) ?: return
        val info = vodInfo[id]
        val ext = info?.ext?.ifEmpty { null } ?: m.ext.ifEmpty { "mp4" }
        downloads.start(
            DownloadItem(
                id = movieKey(id), kind = DownloadKind.movie, mediaID = id, title = m.title,
                subtitle = listOf(m.year, cat.movieCategory(m.categoryID)).filter { it.isNotEmpty() }.joinToString(" · "),
                image = m.poster, durationSecs = info?.durationSecs ?: 0, remoteURL = creds.movieURL(id, ext),
                fileName = "movie-$id.$ext",
            )
        )
    }

    fun downloadEpisode(series: String, ep: Episode) {
        val s = catalog?.series(series) ?: return
        val ext = ep.ext.ifEmpty { "mp4" }
        downloads.start(
            DownloadItem(
                id = episodeKey(ep.id), kind = DownloadKind.episode, mediaID = ep.id, title = ep.title, subtitle = ep.title,
                image = ep.image.ifEmpty { s.cover }, seriesID = series, seriesTitle = s.title, season = ep.season,
                episode = ep.num, durationSecs = ep.durationSecs, remoteURL = creds.episodeURL(ep.id, ext),
                fileName = "episode-${ep.id}.$ext",
            )
        )
    }

    /** The episode before (-1) or after (1) the one playing. */
    fun episodeStep(step: Int): Pair<String, Episode>? {
        val m = now?.media as? Media.Episode ?: return null
        val info = seriesInfo[m.series] ?: return null
        val ep = if (step > 0) info.next(m.id) else info.before(m.id)
        return ep?.let { m.series to it }
    }

    /** The movie before (-1) or after (1) the one playing, in the Movies tab's order. */
    fun movieStep(step: Int): Movie? {
        val m = now?.media as? Media.Movie ?: return null
        val cat = catalog ?: return null
        val items = movieItems
        val pos = items.indexOfFirst { cat.movies[it].id == m.id }
        if (pos < 0) return items.firstOrNull()?.let { cat.movies[it] }
        return items.getOrNull(pos + step)?.let { cat.movies[it] }
    }

    fun stop() {
        noteProgress()
        reconnectJob?.cancel()
        reconnecting = false
        player.stop()
        now = null
        playerPage = false
        downloads.releaseAfterPlayback()
    }

    /** Next (1) or previous (-1) channel: in Quick Access if started there, else in the Live tab's list. Wraps around. */
    fun switchChannel(step: Int) {
        val n = now
        if (n == null) {
            if (settings.channels.isNotEmpty()) playChannel(0)
            return
        }
        val media = n.media
        if (n.quick) {
            val count = settings.channels.size
            if (count == 0) return
            val from = quickPlaying ?: if (step > 0) -1 else 0
            playChannel(((from + step) % count + count) % count)
        } else if (media is Media.Live) {
            val cat = catalog ?: return
            val items = liveItems
            if (items.isEmpty()) return
            val from = items.indexOfFirst { cat.live[it].id == media.id }
            val next = cat.live[items[((from + step) % items.size + items.size) % items.size]].id
            liveSelected = next
            playLive(next, preview = false)
        }
    }

    fun togglePause() {
        val tl = player.timeline ?: return
        player.setPaused(!tl.paused)
    }

    fun seek(t: Double) {
        val tl = player.timeline ?: return
        val last = if (player.isVod) tl.end - 2 else tl.end - 1
        player.seek(t.coerceIn(tl.start, maxOf(last, tl.start)))
    }

    fun goLive() {
        val tl = player.timeline ?: return
        seek(tl.end)
        player.setPaused(false)
    }

    fun setVolume(v: Double) {
        settings = settings.copy(volume = v)
        player.setVolume(v)
    }

    fun toggleMute() {
        settings = settings.copy(muted = !settings.muted)
        player.setMuted(settings.muted)
    }

    /** Notes (and saves) how far the movie or episode playing has got. */
    fun noteProgress() {
        val n = now ?: return
        val key = n.media.progressKey ?: return
        if (!player.isVod) return
        val tl = player.timeline ?: return
        val series = (n.media as? Media.Episode)?.series ?: ""
        library = library.copy(progress = library.progress + (key to WatchProgress(tl.pos, tl.end, nowSecs(), n.title, n.image, series)))
    }

    private fun playerExited(exit: PlayerExit) {
        val current = now ?: return
        when {
            exit is PlayerExit.Failed && !reconnecting -> {
                status = exit.message
                now = null
            }
            exit is PlayerExit.Ended && current.media.isVod -> {
                current.media.progressKey?.let { key ->
                    library.progress[key]?.let { p ->
                        library = library.copy(progress = library.progress + (key to p.copy(pos = p.dur, at = nowSecs())))
                    }
                }
                val next = episodeStep(1)
                if (next != null) {
                    playEpisode(next.first, next.second, fromStart = true, show = false)
                } else {
                    status = "Finished ${current.title}"
                    downloads.releaseAfterPlayback()
                    now = null
                    playerPage = false
                    fullscreen = false
                }
            }
            else -> {
                // Dropped: try again in a few seconds, from where a movie was.
                var retry = current
                if (current.media.isVod) current.media.progressKey?.let { key -> library.progress[key]?.let { retry = retry.copy(startSecs = it.pos) } }
                now = retry
                reconnecting = true
                status = "Disconnected. Trying again in 5 seconds…"
                reconnectJob = scope.launch {
                    delay(RECONNECT_DELAY_MS)
                    val np = now ?: return@launch
                    play(np)
                    reconnecting = true
                }
            }
        }
    }
}

/** Counts as new (banners, badges) when added or changed this recently. */
const val BANNER_NEW_SECS = 7 * 86400L

/**
 * A banner's titles, as indexes into [times] (when each was added or last
 * changed): the picked one first, then those new this week (newest first),
 * topped up with the newest when fewer than five are new; ten at most.
 */
fun bannerIndexes(picked: Int?, times: List<Long>, now: Long = nowSecs()): List<Int> {
    var newest = times.indices.sortedByDescending { times[it] }.take(10)
    val fresh = newest.count { now - times[it] < BANNER_NEW_SECS }
    newest = newest.take(maxOf(fresh, 5)).toMutableList()
    if (picked != null) {
        newest.remove(picked)
        newest.add(0, picked)
    }
    return newest.take(10)
}
