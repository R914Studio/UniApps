import SwiftUI

// The app's state and logic: lists, what's playing, favourites, watch
// progress. Port of the Windows app's main.rs.

enum Tab: Int, CaseIterable, Identifiable {
    case quick, live, movies, series, downloads
    var id: Int { rawValue }

    var label: String {
        switch self {
        case .quick: "Quick Access"
        case .live: "Live"
        case .movies: "Movies"
        case .series: "Series"
        case .downloads: "Downloads"
        }
    }

    var icon: String {
        switch self {
        case .quick: "star"
        case .live: "dot.radiowaves.left.and.right"
        case .movies: "film"
        case .series: "rectangle.stack"
        case .downloads: "arrow.down.circle"
        }
    }
}

/// What is playing.
enum Media: Equatable {
    /// A channel of the provider's list.
    case live(String)
    /// A Quick Access entry with its own stream URL.
    case custom
    /// A past programme of a channel.
    case catchup(String)
    case movie(String)
    case episode(series: String, id: String)

    /// Has a length and ends (movies, episodes, recordings).
    var isVod: Bool {
        switch self {
        case .catchup, .movie, .episode: true
        case .live, .custom: false
        }
    }

    /// Key of its watch position in the library.
    var progressKey: String? {
        switch self {
        case .movie(let id): movieKey(id)
        case .episode(_, let id): episodeKey(id)
        default: nil
        }
    }
}

struct NowPlaying: Equatable {
    var media: Media
    var title: String
    /// Under the title in the player: channel group, or series and episode.
    var subtitle = ""
    var url: String
    /// Picture kept with the watch position (Continue watching).
    var image = ""
    /// Started from Quick Access: next / previous move through it.
    var quick = false
    /// The preview of the Live tab (stops when leaving the tab).
    var preview = false
    /// Seconds in to start at (resuming, reconnecting).
    var startSecs = 0.0
}

enum Filter: Hashable {
    case all, favourites
    case category(String)
}

enum LiveSort: String, CaseIterable { case number = "Number", name = "Name", added = "Newest" }

enum VodSort: String, CaseIterable {
    case added = "Recently added", name = "Name", rating = "Rating", year = "Year"
    var next: VodSort {
        let all = VodSort.allCases
        return all[(all.firstIndex(of: self)! + 1) % all.count]
    }
}

/// Seconds jumped by the rewind / forward buttons.
let skipSecs = 30.0
/// Within this many seconds of the newest buffered moment counts as live.
let liveSlackSecs = 4.0
/// Timeshift window for live channels (memory-backed on the phone).
let timeshiftSecs = 30.0 * 60
private let reconnectDelay: UInt64 = 5_000_000_000

@MainActor
final class AppModel: ObservableObject {
    @Published var settings = Settings.load() {
        didSet {
            settings.save()
            if settings.channels != oldValue.channels { dataGen += 1 }
            if settings.picture != oldValue.picture { player.setPicture(settings.picture) }
        }
    }
    @Published var library = Library.load() {
        didSet {
            library.save()
            if library.favMovies != oldValue.favMovies || library.favSeries != oldValue.favSeries { dataGen += 1 }
        }
    }
    @Published private(set) var catalog: Catalog?
    @Published private(set) var guide: Guide?
    @Published private(set) var loading = false
    @Published var status = ""
    @Published var tab = Tab.quick {
        didSet {
            if oldValue != tab, now?.preview == true { stop() }
            playerPage = false
        }
    }
    /// The big player over the current tab.
    @Published var playerPage = false
    @Published var fullscreen = false
    @Published var search: [Tab: String] = [:]
    @Published var showSettings = false
    @Published private(set) var now: NowPlaying?
    @Published private(set) var reconnecting = false
    @Published var vodInfo: [String: VodInfo] = [:]
    @Published var seriesInfo: [String: SeriesInfo] = [:]

    // Tab state
    @Published var liveFilter = Filter.all
    @Published var liveSort = LiveSort.number
    @Published var liveSelected: String?
    @Published var liveGuide = false
    @Published var liveCatchup = false
    @Published var movieFilter = Filter.all
    @Published var movieSort = VodSort.added
    /// The movie picked from the posters; it goes first in the banner.
    @Published var movieSelected: String? {
        // Picking (or playing) a movie always turns the banner back to it, even if it was already picked.
        didSet { movieBanner = 0 }
    }
    /// The page each banner shows (Movies, Series).
    @Published var movieBanner = 0
    @Published var seriesBanner = 0 {
        didSet { if seriesBanner != oldValue { seriesSeason = nil } }
    }
    /// The search bar is open over the header.
    @Published var searchOpen = false
    @Published var seriesFilter = Filter.all
    @Published var seriesSort = VodSort.added
    /// The series picked from the posters; it goes first in the banner.
    @Published var seriesSelected: String? {
        // Picking (or playing) a series always turns the banner back to it, even if it was already picked.
        didSet {
            if seriesSelected != oldValue { seriesSeason = nil }
            if seriesBanner != 0 { seriesBanner = 0 }
        }
    }
    @Published var seriesSeason: Int?
    @Published var quickEditing = false
    /// The Picture panel is open (full screen keeps its controls up meanwhile).
    @Published var pictureOpen = false

    let player = MPVPlayer()
    let downloads = DownloadManager.shared
    /// Bumped whenever the lists' inputs change (catalog, favourites).
    private var dataGen = 0
    private var listCache: [String: (String, [Int])] = [:]
    private var progressTimer: Timer?
    private var reconnectTask: Task<Void, Never>?
    private var infoLoading: Set<String> = []
    /// Demo data for screenshots (launched with -UNITVDemo).
    let demo = ProcessInfo.processInfo.arguments.contains("-UNITVDemo")

    var creds: Creds { settings.creds }

    init() {
        player.onExit = { [weak self] exit in self?.playerExited(exit) }
        // Closing the picture-in-picture window (its ✕) stops the video and its sound.
        player.onPiPClosed = { [weak self] in self?.stop() }
        player.setPicture(settings.picture)
        progressTimer = Timer.scheduledTimer(withTimeInterval: 3, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.noteProgress(save: false) }
        }
        if demo {
            loadDemo()
        } else if settings.hasCredentials {
            reload(force: false)
        } else {
            status = "Enter your IPTV server details to get started."
            showSettings = true
        }
    }

    // MARK: Data

    /// The load in progress (a newer one replaces it).
    private var loadTask: Task<Void, Never>?
    /// Bumped when the IPTV account changes: answers for an older account are dropped.
    private var accountGen = 0

    func reload(force: Bool) {
        guard settings.hasCredentials else { return }
        loadTask?.cancel()
        loading = true
        status = force ? "Reloading lists…" : "Connecting…"
        let creds = self.creds
        let gen = accountGen
        loadTask = Task {
            do {
                let cat = try await Task.detached(priority: .userInitiated) { try await fetchCatalog(creds, force: force) }.value
                guard gen == accountGen, !Task.isCancelled else { return }
                catalog = cat
                status = cat.summary
                dataGen += 1
            } catch {
                guard gen == accountGen, !Task.isCancelled else { return }
                status = error.localizedDescription
            }
            loading = false
            if let g = try? await fetchGuide(creds, force: force), gen == accountGen {
                guide = g
            }
        }
    }

    /// A new IPTV account: everything from the old one goes (what plays, the
    /// lists, the guide, details, picks, filters and searches), then its lists load.
    func switchAccount() {
        accountGen += 1
        loadTask?.cancel()
        stop()
        catalog = nil
        guide = nil
        vodInfo = [:]
        seriesInfo = [:]
        infoLoading = []
        liveSelected = nil
        liveFilter = .all
        liveGuide = false
        liveCatchup = false
        movieFilter = .all
        movieSelected = nil
        seriesFilter = .all
        seriesSelected = nil
        seriesSeason = nil
        search = [:]
        searchOpen = false
        playerPage = false
        listCache = [:]
        dataGen += 1
        loading = false
        reload(force: true)
    }

    /// Movie details (plot, backdrop…), loading them if needed.
    func vodInfo(_ id: String) -> VodInfo? {
        if let info = vodInfo[id] { return info }
        guard !demo, !infoLoading.contains("m" + id) else { return nil }
        infoLoading.insert("m" + id)
        let creds = self.creds
        let gen = accountGen
        Task {
            if let info = try? await fetchVodInfo(creds, id: id), gen == accountGen { vodInfo[id] = info }
            infoLoading.remove("m" + id)
        }
        return nil
    }

    /// Seasons and episodes of a series, loading them if needed.
    func seriesInfo(_ id: String) -> SeriesInfo? {
        if let info = seriesInfo[id] { return info }
        guard !demo, !infoLoading.contains("s" + id) else { return nil }
        infoLoading.insert("s" + id)
        let creds = self.creds
        let gen = accountGen
        Task {
            if let info = try? await fetchSeriesInfo(creds, id: id), gen == accountGen { seriesInfo[id] = info }
            infoLoading.remove("s" + id)
        }
        return nil
    }

    // MARK: Lists

    /// The Movies banner: the picked movie, then those new this week.
    var movieBannerItems: [Int] {
        guard let cat = catalog else { return [] }
        return cached("movieBanner", key: movieSelected ?? "") {
            bannerIndexes(picked: movieSelected.flatMap { cat.movieIndex[$0] }, times: cat.movies.map(\.added))
        }
    }

    /// The Series banner: the picked series, then those with new episodes.
    var seriesBannerItems: [Int] {
        guard let cat = catalog else { return [] }
        return cached("seriesBanner", key: seriesSelected ?? "") {
            bannerIndexes(picked: seriesSelected.flatMap { cat.seriesIndex[$0] }, times: cat.series.map(\.lastModified))
        }
    }

    /// The series the Series banner shows now (its seasons are listed under it).
    var seriesInBanner: Series? {
        guard let cat = catalog else { return nil }
        let items = seriesBannerItems
        return items.isEmpty ? nil : cat.series[items[min(seriesBanner, items.count - 1)]]
    }

    private func cached(_ name: String, key: String, build: () -> [Int]) -> [Int] {
        let full = "\(key)|\(dataGen)"
        if let hit = listCache[name], hit.0 == full { return hit.1 }
        let items = build()
        listCache[name] = (full, items)
        return items
    }

    /// Provider live categories with channels, in the viewer's order.
    var orderedLiveCategories: [Category] {
        guard let cat = catalog else { return [] }
        let rank = Dictionary(settings.liveCategoryOrder.enumerated().map { ($1, $0) }, uniquingKeysWith: { a, _ in a })
        return cat.liveCategories.filter { $0.count > 0 }.enumerated()
            .sorted { (rank[$0.element.id] ?? Int.max, $0.offset) < (rank[$1.element.id] ?? Int.max, $1.offset) }
            .map(\.element)
    }

    func moveLiveCategory(from: Int, to: Int) {
        var ids = orderedLiveCategories.map(\.id)
        guard ids.indices.contains(from), ids.indices.contains(to) else { return }
        ids.insert(ids.remove(at: from), at: to)
        settings.liveCategoryOrder = ids
    }

    /// The Live tab's channels (indices into catalog.live), filtered and sorted.
    var liveItems: [Int] {
        guard let cat = catalog else { return [] }
        let q = (search[.live] ?? "").trimmingCharacters(in: .whitespaces).lowercased()
        return cached("live", key: "\(liveFilter)|\(q)|\(liveSort)") {
            var items: [Int]
            if !q.isEmpty {
                items = cat.live.indices.filter { cat.live[$0].nameLC.contains(q) }
            } else {
                switch liveFilter {
                case .all: items = Array(cat.live.indices)
                case .favourites: items = settings.channels.filter { $0.customURL.isEmpty }.compactMap { cat.liveIndex[$0.streamID] }
                case .category(let id): items = cat.live.indices.filter { cat.live[$0].categoryID == id }
                }
            }
            switch liveSort {
            case .number where liveFilter == .favourites && q.isEmpty: break
            case .number: items.sort { cat.live[$0].num < cat.live[$1].num }
            case .name: items.sort { cat.live[$0].title.localizedCaseInsensitiveCompare(cat.live[$1].title) == .orderedAscending }
            case .added: items.sort { cat.live[$0].added > cat.live[$1].added }
            }
            return items
        }
    }

    var movieItems: [Int] {
        guard let cat = catalog else { return [] }
        let q = (search[.movies] ?? "").trimmingCharacters(in: .whitespaces).lowercased()
        return cached("movies", key: "\(movieFilter)|\(q)|\(movieSort)") {
            var items: [Int]
            if !q.isEmpty {
                items = cat.movies.indices.filter { cat.movies[$0].nameLC.contains(q) }
            } else {
                switch movieFilter {
                case .all: items = Array(cat.movies.indices)
                case .favourites: items = library.favMovies.compactMap { cat.movieIndex[$0] }
                case .category(let id): items = cat.movies.indices.filter { cat.movies[$0].categoryID == id }
                }
            }
            let m = cat.movies
            switch movieSort {
            case .added: items.sort { m[$0].added > m[$1].added }
            case .name: items.sort { m[$0].title.localizedCaseInsensitiveCompare(m[$1].title) == .orderedAscending }
            case .rating: items.sort { m[$0].rating > m[$1].rating }
            case .year: items.sort { (m[$0].year, m[$0].added) > (m[$1].year, m[$1].added) }
            }
            return items
        }
    }

    var seriesItems: [Int] {
        guard let cat = catalog else { return [] }
        let q = (search[.series] ?? "").trimmingCharacters(in: .whitespaces).lowercased()
        return cached("series", key: "\(seriesFilter)|\(q)|\(seriesSort)") {
            var items: [Int]
            if !q.isEmpty {
                items = cat.series.indices.filter { cat.series[$0].nameLC.contains(q) }
            } else {
                switch seriesFilter {
                case .all: items = Array(cat.series.indices)
                case .favourites: items = library.favSeries.compactMap { cat.seriesIndex[$0] }
                case .category(let id): items = cat.series.indices.filter { cat.series[$0].categoryID == id }
                }
            }
            let s = cat.series
            switch seriesSort {
            case .added: items.sort { s[$0].lastModified > s[$1].lastModified }
            case .name: items.sort { s[$0].title.localizedCaseInsensitiveCompare(s[$1].title) == .orderedAscending }
            case .rating: items.sort { s[$0].rating > s[$1].rating }
            case .year: items.sort { s[$0].year > s[$1].year }
            }
            return items
        }
    }

    // MARK: Quick Access

    func quickIndex(_ id: String) -> Int? {
        settings.channels.firstIndex { $0.customURL.isEmpty && $0.streamID == id }
    }

    func toggleQuick(_ id: String) {
        if let i = quickIndex(id) {
            settings.channels.remove(at: i)
        } else {
            let name = catalog?.live(id)?.name ?? id
            settings.channels.append(Channel(name: name, streamID: id))
        }
    }

    /// The Quick Access tile of what is playing, if it is one.
    var quickPlaying: Int? {
        guard let now else { return nil }
        switch now.media {
        case .live(let id): return quickIndex(id)
        case .custom: return settings.channels.firstIndex { !$0.customURL.isEmpty && $0.customURL == now.url }
        default: return nil
        }
    }

    // MARK: Playback

    var isPlaying: Bool { player.isPlaying }

    func play(_ np: NowPlaying) {
        var np = np
        // Screenshots: everything plays the bundled test video.
        if demo, let file = Bundle.main.path(forResource: "demo-video", ofType: "mp4") {
            np.url = file
        }
        noteProgress(save: true)
        reconnectTask?.cancel()
        reconnecting = false
        let opts = PlayOpts(volume: settings.volume, muted: settings.muted, timeshiftSecs: timeshiftSecs,
                            vod: np.media.isVod, startSecs: np.startSecs)
        // One connection: downloads wait while something plays online.
        if np.url.hasPrefix("/") {
            downloads.releaseAfterPlayback()
        } else {
            downloads.holdForPlayback()
        }
        player.play(np.url, title: np.title, opts: opts)
        status = "Playing \(np.title)"
        if case .episode(let series, let id) = np.media {
            library.lastEpisode[series] = id
        }
        now = np
    }

    func playChannel(_ index: Int) {
        guard settings.channels.indices.contains(index) else { return }
        let ch = settings.channels[index]
        let live = catalog?.live(ch.streamID)
        play(NowPlaying(
            media: ch.customURL.isEmpty ? .live(ch.streamID) : .custom, title: ch.name,
            subtitle: live.map { catalog!.liveCategory($0.categoryID) } ?? "", url: settings.streamURL(ch),
            image: live?.icon ?? "", quick: true))
    }

    func playLive(_ id: String, preview: Bool) {
        guard let cat = catalog, let s = cat.live(id) else { return }
        play(NowPlaying(media: .live(id), title: s.name, subtitle: cat.liveCategory(s.categoryID),
                        url: creds.liveURL(id, format: settings.streamFormat), image: s.icon, preview: preview))
    }

    /// Watch channel `id` in the big player.
    func watchLive(_ id: String, show: Bool = true) {
        liveSelected = id
        if now?.media == .live(id) && isPlaying {
            now?.preview = false
        } else {
            playLive(id, preview: false)
        }
        if show { fullscreen = true }
    }

    func playCatchup(_ id: String, _ prog: Programme, show: Bool = true) {
        guard let s = catalog?.live(id) else { return }
        play(NowPlaying(media: .catchup(id), title: prog.title,
                        subtitle: "\(s.title) · \(dayLabel(prog.start)) \(clock(prog.start))",
                        url: creds.catchupURL(id, start: prog.startServer, minutes: prog.minutes), image: s.icon))
        if show { fullscreen = true }
    }

    func playMovie(_ id: String, fromStart: Bool = false, show: Bool = true) {
        guard let cat = catalog, let m = cat.movie(id) else { return }
        let info = vodInfo[id]
        var start = 0.0
        if !fromStart, let p = library.progress[movieKey(id)], p.resumable { start = p.pos - 5 }
        // The Movies banner follows whatever movie plays (Continue watching, next/previous).
        movieSelected = id
        let ext = (info?.ext).flatMap { $0.isEmpty ? nil : $0 } ?? m.ext
        let image = (info?.backdrop).flatMap { $0.isEmpty ? nil : $0 } ?? m.poster
        play(NowPlaying(media: .movie(id), title: m.title,
                        subtitle: [m.year, cat.movieCategory(m.categoryID)].filter { !$0.isEmpty }.joined(separator: " · "),
                        url: downloads.localURL(movieKey(id))?.path ?? creds.movieURL(id, ext: ext), image: image, startSecs: start))
        if show { fullscreen = true }
    }

    func playEpisode(series: String, _ ep: Episode, fromStart: Bool = false, show: Bool = true) {
        guard let s = catalog?.series(series) else { return }
        var start = 0.0
        if !fromStart, let p = library.progress[episodeKey(ep.id)], p.resumable { start = p.pos - 5 }
        // The Series banner follows whatever series plays (as Movies does).
        let keepSeason = seriesSeason
        seriesSelected = series
        if seriesSeason == nil { seriesSeason = keepSeason ?? ep.season }
        play(NowPlaying(media: .episode(series: series, id: ep.id), title: "\(s.title) · S\(ep.season) E\(ep.num)",
                        subtitle: ep.title, url: downloads.localURL(episodeKey(ep.id))?.path ?? creds.episodeURL(ep.id, ext: ep.ext),
                        image: s.backdrop.isEmpty ? s.cover : s.backdrop, startSecs: start))
        if show { fullscreen = true }
    }

    /// Plays a download from the iPhone (works offline, without the lists).
    func playDownload(_ item: DownloadItem, fromStart: Bool = false, show: Bool = true) {
        guard let file = downloads.localURL(item.id) else { return }
        var start = 0.0
        if !fromStart, let p = library.progress[item.id], p.resumable { start = p.pos - 5 }
        let media: Media = item.kind == .movie ? .movie(item.mediaID) : .episode(series: item.seriesID, id: item.mediaID)
        let title = item.kind == .movie ? item.title : "\(item.seriesTitle) · S\(item.season) E\(item.episode)"
        play(NowPlaying(media: media, title: title, subtitle: item.subtitle, url: file.path, image: item.image, startSecs: start))
        if show { fullscreen = true }
    }

    func downloadMovie(_ id: String) {
        guard let cat = catalog, let m = cat.movie(id) else { return }
        let info = vodInfo[id]
        let ext = (info?.ext).flatMap { $0.isEmpty ? nil : $0 } ?? (m.ext.isEmpty ? "mp4" : m.ext)
        downloads.start(DownloadItem(
            id: movieKey(id), kind: .movie, mediaID: id, title: m.title,
            subtitle: [m.year, cat.movieCategory(m.categoryID)].filter { !$0.isEmpty }.joined(separator: " · "),
            image: m.poster, durationSecs: info?.durationSecs ?? 0, remoteURL: creds.movieURL(id, ext: ext),
            fileName: "movie-\(id).\(ext)"))
    }

    func downloadEpisode(series: String, _ ep: Episode) {
        guard let s = catalog?.series(series) else { return }
        let ext = ep.ext.isEmpty ? "mp4" : ep.ext
        downloads.start(DownloadItem(
            id: episodeKey(ep.id), kind: .episode, mediaID: ep.id, title: ep.title, subtitle: ep.title,
            image: ep.image.isEmpty ? s.cover : ep.image, seriesID: series, seriesTitle: s.title,
            season: ep.season, episode: ep.num, durationSecs: ep.durationSecs,
            remoteURL: creds.episodeURL(ep.id, ext: ext), fileName: "episode-\(ep.id).\(ext)"))
    }

    /// The episode before (-1) or after (1) the one playing.
    func episodeStep(_ step: Int) -> (String, Episode)? {
        guard case .episode(let series, let id)? = now?.media, let info = seriesInfo[series] else { return nil }
        let ep = step > 0 ? info.next(after: id) : info.before(id)
        return ep.map { (series, $0) }
    }

    /// The movie before (-1) or after (1) the one playing, in the Movies tab's order.
    func movieStep(_ step: Int) -> Movie? {
        guard case .movie(let id)? = now?.media, let cat = catalog else { return nil }
        let items = movieItems
        guard let pos = items.firstIndex(where: { cat.movies[$0].id == id }) else { return items.first.map { cat.movies[$0] } }
        let next = pos + step
        return items.indices.contains(next) ? cat.movies[items[next]] : nil
    }

    func stop() {
        noteProgress(save: true)
        reconnectTask?.cancel()
        reconnecting = false
        player.stop()
        now = nil
        playerPage = false
        downloads.releaseAfterPlayback()
    }

    /// Next (1) or previous (-1) channel: in Quick Access if started there,
    /// else in the Live tab's list. Wraps around.
    func switchChannel(_ step: Int) {
        guard let now else {
            if !settings.channels.isEmpty { playChannel(0) }
            return
        }
        if now.quick {
            let n = settings.channels.count
            guard n > 0 else { return }
            let from = quickPlaying ?? (step > 0 ? -1 : 0)
            playChannel(((from + step) % n + n) % n)
        } else if case .live(let id) = now.media, let cat = catalog {
            let items = liveItems
            guard !items.isEmpty else { return }
            let from = items.firstIndex { cat.live[$0].id == id } ?? -1
            let next = cat.live[items[((from + step) % items.count + items.count) % items.count]].id
            liveSelected = next
            playLive(next, preview: false)
        }
    }

    func togglePause() {
        guard let tl = player.timeline else { return }
        player.setPaused(!tl.paused)
    }

    func seek(_ t: Double) {
        guard let tl = player.timeline else { return }
        let last = player.isVod ? tl.end - 2 : tl.end - 1
        player.seek(to: min(max(t, tl.start), max(last, tl.start)))
    }

    func goLive() {
        guard let tl = player.timeline else { return }
        seek(tl.end)
        player.setPaused(false)
    }

    func setVolume(_ v: Double) {
        settings.volume = v
        player.setVolume(v)
    }

    func toggleMute() {
        settings.muted.toggle()
        player.setMuted(settings.muted)
    }

    /// Notes (and saves) how far the movie or episode playing has got.
    func noteProgress(save: Bool) {
        guard let now, let key = now.media.progressKey, player.isVod, let tl = player.timeline else { return }
        var series = ""
        if case .episode(let s, _) = now.media { series = s }
        library.progress[key] = WatchProgress(pos: tl.pos, dur: tl.end, at: nowSecs(), title: now.title, image: now.image, series: series)
    }

    private func playerExited(_ exit: PlayerExit) {
        guard let current = now else { return }
        switch exit {
        case .failed(let message) where !reconnecting:
            status = message
            now = nil
        case .ended where current.media.isVod:
            if let key = current.media.progressKey, var p = library.progress[key] {
                p.pos = p.dur
                p.at = nowSecs()
                library.progress[key] = p
            }
            if let next = episodeStep(1) {
                playEpisode(series: next.0, next.1, fromStart: true, show: false)
            } else {
                status = "Finished \(current.title)"
                downloads.releaseAfterPlayback()
                now = nil
                playerPage = false
                fullscreen = false
            }
        default:
            // Dropped: try again in a few seconds, from where a movie was.
            var retry = current
            if current.media.isVod, let key = current.media.progressKey, let p = library.progress[key] {
                retry.startSecs = p.pos
            }
            now = retry
            reconnecting = true
            status = "Disconnected. Trying again in 5 seconds…"
            reconnectTask = Task {
                try? await Task.sleep(nanoseconds: reconnectDelay)
                guard !Task.isCancelled, let np = self.now else { return }
                self.play(np)
                self.reconnecting = true
            }
        }
    }

    // MARK: Demo data (screenshots only)

    private func loadDemo() {
        catalog = DemoData.catalog()
        guide = DemoData.guide()
        settings.channels = DemoData.quickChannels(catalog!)
        status = catalog!.summary
        let screen = UserDefaults.standard.string(forKey: "UNITVScreen") ?? ""
        switch screen {
        case "live": tab = .live; liveSelected = catalog!.live[3].id
        case "guide": tab = .live; liveGuide = true
        case "movies": tab = .movies
        case "series": tab = .series; seriesSelected = catalog!.series[0].id; seriesInfo[catalog!.series[0].id] = DemoData.seriesInfo()
        case "settings": showSettings = true
        case "search": tab = .movies; searchOpen = true; search[.movies] = "the"
        case "downloads":
            tab = .downloads
            downloads.setDemo(DemoData.downloads(catalog!))
        // Playing, to check the video's size and place everywhere.
        case "quick-play":
            playChannel(6)
        case "live-play":
            tab = .live
            liveSelected = catalog!.live[6].id
            playLive(catalog!.live[6].id, preview: true)
        case "full-play":
            playChannel(6)
            fullscreen = true
        case "movies-play":
            tab = .movies
            playMovie(catalog!.movies[1].id, show: false)
        case "series-play":
            let s = catalog!.series[0]
            let info = DemoData.seriesInfo()
            tab = .series
            seriesSelected = s.id
            seriesInfo[s.id] = info
            playEpisode(series: s.id, info.first()!, show: false)
        default: break
        }
    }
}

/// Counts as new (banners, badges) when added or changed this recently.
let bannerNewSecs = 7 * 86400

/// A banner's titles, as indexes into `times` (when each was added or last
/// changed): the picked one first, then those new this week (newest first),
/// topped up with the newest when fewer than five are new; ten at most.
func bannerIndexes(picked: Int?, times: [Int], now: Int = nowSecs()) -> [Int] {
    var newest = Array(times.indices.sorted { times[$0] > times[$1] }.prefix(10))
    let fresh = newest.filter { now - times[$0] < bannerNewSecs }.count
    newest = Array(newest.prefix(max(fresh, 5)))
    if let p = picked {
        newest.removeAll { $0 == p }
        newest.insert(p, at: 0)
    }
    return Array(newest.prefix(10))
}
