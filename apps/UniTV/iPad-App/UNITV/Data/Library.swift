import Foundation

// What the viewer keeps between runs: settings (login, favourite channels,
// layout), and the library (favourite movies and series, watch progress).
// Port of the Windows app's config.rs and library.rs.

/// Watched this much (of the duration) or more counts as finished.
let finishedFraction = 0.94
/// Less than this many seconds in doesn't count as started.
private let startedSecs = 60.0

func appSupportFile(_ name: String) -> URL {
    let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("UNITV")
    try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    return dir.appendingPathComponent(name)
}

/// A Quick Access entry: a channel of the provider, or a stream URL.
struct Channel: Codable, Equatable, Identifiable {
    var name: String
    /// Xtream stream id (used when `customURL` is empty).
    var streamID: String = ""
    /// Optional full stream URL that overrides the Xtream id.
    var customURL: String = ""
    var id: String { customURL.isEmpty ? "live:\(streamID)" : "url:\(customURL)" }

    enum CodingKeys: String, CodingKey {
        case name
        case streamID = "stream_id"
        case customURL = "custom_url"
    }
}

struct Settings: Codable, Equatable {
    var server = ""
    var username = ""
    var password = ""
    /// "ts" or "m3u8".
    var streamFormat = "ts"
    var volume = 80.0
    var muted = false
    var channels: [Channel] = []
    /// Live category ids in the order they were dragged into.
    var liveCategoryOrder: [String] = []
    /// Picture settings for everything that plays.
    var picture = Picture()

    enum CodingKeys: String, CodingKey {
        case server, username, password, volume, muted, channels, picture
        case streamFormat = "stream_format"
        case liveCategoryOrder = "live_category_order"
    }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        server = try c.decodeIfPresent(String.self, forKey: .server) ?? ""
        username = try c.decodeIfPresent(String.self, forKey: .username) ?? ""
        password = try c.decodeIfPresent(String.self, forKey: .password) ?? ""
        streamFormat = try c.decodeIfPresent(String.self, forKey: .streamFormat) ?? "ts"
        volume = try c.decodeIfPresent(Double.self, forKey: .volume) ?? 80
        muted = try c.decodeIfPresent(Bool.self, forKey: .muted) ?? false
        channels = try c.decodeIfPresent([Channel].self, forKey: .channels) ?? []
        liveCategoryOrder = try c.decodeIfPresent([String].self, forKey: .liveCategoryOrder) ?? []
        picture = (try? c.decodeIfPresent(Picture.self, forKey: .picture)) ?? Picture()
        if streamFormat != "m3u8" { streamFormat = "ts" }
    }

    var creds: Creds { Creds(server: server, user: username, pass: password) }
    var hasCredentials: Bool { !server.trimmingCharacters(in: .whitespaces).isEmpty && !username.trimmingCharacters(in: .whitespaces).isEmpty }

    func streamURL(_ ch: Channel) -> String {
        let custom = ch.customURL.trimmingCharacters(in: .whitespaces)
        return custom.isEmpty ? creds.liveURL(ch.streamID.trimmingCharacters(in: .whitespaces), format: streamFormat) : custom
    }

    static func load() -> Settings {
        (try? JSONDecoder().decode(Settings.self, from: Data(contentsOf: appSupportFile("config.json")))) ?? Settings()
    }

    func save() {
        let enc = JSONEncoder()
        enc.outputFormatting = .prettyPrinted
        try? enc.encode(self).write(to: appSupportFile("config.json"), options: .atomic)
    }
}

struct WatchProgress: Codable, Equatable {
    var pos: Double
    var dur: Double
    /// When it was last watched (Unix seconds).
    var at: Int
    var title: String
    /// Wide picture for the Continue watching row (backdrop, else poster).
    var image: String = ""
    /// Episodes: the series they belong to.
    var series: String = ""

    var fraction: Double { dur > 0 ? min(max(pos / dur, 0), 1) : 0 }
    var finished: Bool { dur > 0 && pos >= dur * finishedFraction }
    /// Started and not finished: worth resuming.
    var resumable: Bool { pos >= startedSecs && !finished }
}

func movieKey(_ id: String) -> String { "m:\(id)" }
func episodeKey(_ id: String) -> String { "e:\(id)" }

struct Library: Codable, Equatable {
    var favMovies: [String] = []
    var favSeries: [String] = []
    /// By `movieKey` / `episodeKey`.
    var progress: [String: WatchProgress] = [:]
    /// Series id -> the episode id watched most recently.
    var lastEpisode: [String: String] = [:]

    enum CodingKeys: String, CodingKey {
        case progress
        case favMovies = "fav_movies"
        case favSeries = "fav_series"
        case lastEpisode = "last_episode"
    }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        favMovies = try c.decodeIfPresent([String].self, forKey: .favMovies) ?? []
        favSeries = try c.decodeIfPresent([String].self, forKey: .favSeries) ?? []
        progress = try c.decodeIfPresent([String: WatchProgress].self, forKey: .progress) ?? [:]
        lastEpisode = try c.decodeIfPresent([String: String].self, forKey: .lastEpisode) ?? [:]
    }

    static func load() -> Library {
        (try? JSONDecoder().decode(Library.self, from: Data(contentsOf: appSupportFile("library.json")))) ?? Library()
    }

    func save() {
        try? JSONEncoder().encode(self).write(to: appSupportFile("library.json"), options: .atomic)
    }

    func isFavMovie(_ id: String) -> Bool { favMovies.contains(id) }
    func isFavSeries(_ id: String) -> Bool { favSeries.contains(id) }

    mutating func toggleFavMovie(_ id: String) { Library.toggle(&favMovies, id) }
    mutating func toggleFavSeries(_ id: String) { Library.toggle(&favSeries, id) }

    /// Movies started and not finished, most recent first.
    /// Series whose last-watched episode is started and not finished, most
    /// recent first.
    func continueSeries() -> [(series: String, episode: String, progress: WatchProgress)] {
        lastEpisode.compactMap { s, e in
            progress[episodeKey(e)].flatMap { $0.resumable ? (series: s, episode: e, progress: $0) : nil }
        }
        .sorted { $0.progress.at > $1.progress.at }
    }

    func continueMovies() -> [(String, WatchProgress)] {
        progress.filter { $0.key.hasPrefix("m:") && $0.value.resumable }
            .map { (String($0.key.dropFirst(2)), $0.value) }
            .sorted { $0.1.at > $1.1.at }
    }

    private static func toggle(_ list: inout [String], _ id: String) {
        if let i = list.firstIndex(of: id) {
            list.remove(at: i)
        } else {
            list.append(id)
        }
    }
}
