import Foundation

// Xtream Codes API client (player_api.php): the account, live channels,
// movies and series. The big lists are kept on disk so the app starts
// quickly; Reload fetches them again. Port of the Windows app's xtream.rs.

/// Lists older than this are fetched again on start.
let catalogMaxAge: TimeInterval = 12 * 3600

/// Server address and login, as used in API and stream URLs.
struct Creds: Equatable {
    /// "http://host:port", no trailing slash.
    let base: String
    let user: String
    let pass: String

    init(server: String, user: String, pass: String) {
        base = normalizeServer(server)
        self.user = user.trimmingCharacters(in: .whitespaces)
        self.pass = pass.trimmingCharacters(in: .whitespaces)
    }

    var isEmpty: Bool { user.isEmpty || base == "http://" }

    /// Folder for this account's cached lists and guide.
    var cacheDir: URL {
        cacheRoot().appendingPathComponent(String(format: "%016llx", fnv64("\(base)|\(user)")))
    }

    func liveURL(_ id: String, format: String) -> String {
        "\(base)/live/\(user)/\(pass)/\(id).\(format)"
    }

    func movieURL(_ id: String, ext: String) -> String {
        "\(base)/movie/\(user)/\(pass)/\(id).\(extOrDefault(ext))"
    }

    func episodeURL(_ id: String, ext: String) -> String {
        "\(base)/series/\(user)/\(pass)/\(id).\(extOrDefault(ext))"
    }

    /// A past programme of a channel the provider records. `start` is in the
    /// server's time, as "YYYY-MM-DD:HH-MM".
    func catchupURL(_ id: String, start: String, minutes: Int) -> String {
        "\(base)/timeshift/\(user)/\(pass)/\(max(minutes, 1))/\(start)/\(id).ts"
    }

    var xmltvURL: URL? {
        var c = URLComponents(string: base + "/xmltv.php")
        c?.queryItems = [URLQueryItem(name: "username", value: user), URLQueryItem(name: "password", value: pass)]
        return c?.url
    }

    func apiURL(action: String?, extra: [(String, String)] = []) -> URL? {
        var c = URLComponents(string: base + "/player_api.php")
        var items = [URLQueryItem(name: "username", value: user), URLQueryItem(name: "password", value: pass)]
        if let action {
            items.append(URLQueryItem(name: "action", value: action))
        }
        items += extra.map { URLQueryItem(name: $0.0, value: $0.1) }
        c?.queryItems = items
        return c?.url
    }

    /// The decoded JSON of an API call.
    func api(_ action: String?, extra: [(String, String)] = []) async throws -> Any {
        try JSONSerialization.jsonObject(with: try await apiData(action, extra: extra))
    }

    func apiData(_ action: String?, extra: [(String, String)] = []) async throws -> Data {
        guard let url = apiURL(action: action, extra: extra) else {
            throw AppError("That server address doesn't look right.")
        }
        return try await download(url)
    }
}

private func extOrDefault(_ ext: String) -> String {
    let e = ext.trimmingCharacters(in: .whitespaces)
    return e.isEmpty ? "mp4" : e
}

/// An error with a message meant for the screen.
struct AppError: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

let httpSession: URLSession = {
    let config = URLSessionConfiguration.default
    config.timeoutIntervalForRequest = 60
    config.httpAdditionalHeaders = ["User-Agent": "UNITV/0.2"]
    return URLSession(configuration: config)
}()

func download(_ url: URL) async throws -> Data {
    let data: Data
    let response: URLResponse
    do {
        (data, response) = try await httpSession.data(from: url)
    } catch {
        throw AppError("Request failed: \(error.localizedDescription)")
    }
    if let http = response as? HTTPURLResponse, http.statusCode != 200 {
        throw AppError("The server answered with HTTP \(http.statusCode).")
    }
    return data
}

/// Caches that can be thrown away (lists, guide, pictures).
func cacheRoot() -> URL {
    FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent("UNITV")
}

/// FNV-1a: a stable hash for cache file names.
func fnv64(_ s: String) -> UInt64 {
    s.utf8.reduce(0xcbf2_9ce4_8422_2325) { ($0 ^ UInt64($1)) &* 0x100_0000_01b3 }
}

struct Category: Identifiable, Equatable {
    let id: String
    let name: String
    /// How many items of the list are in it.
    var count = 0
}

struct LiveStream: Identifiable, Equatable {
    let id: String
    let num: Int
    /// As the provider writes it, e.g. "AR: MBC 1 ᴴᴰ".
    let name: String
    /// Without the country prefix and quality marks: "MBC 1".
    let title: String
    /// "HD", "4K", "RAW"... or empty.
    let quality: String
    let nameLC: String
    let categoryID: String
    let icon: String
    /// Key into the TV guide.
    let epgID: String
    /// Days of past programmes the provider keeps (0 = no catch-up).
    let archiveDays: Int
    let added: Int
}

struct Movie: Identifiable, Equatable {
    let id: String
    let title: String
    let year: String
    let nameLC: String
    let categoryID: String
    let poster: String
    /// Out of 10 (0 = unknown).
    let rating: Double
    let added: Int
    let ext: String
    let is4K: Bool
    let trailer: String
}

struct Series: Identifiable, Equatable {
    let id: String
    let title: String
    let year: String
    let nameLC: String
    let categoryID: String
    let cover: String
    let backdrop: String
    let plot: String
    let genre: String
    let rating: Double
    let lastModified: Int
    let trailer: String
}

struct Catalog {
    var liveCategories: [Category] = []
    var movieCategories: [Category] = []
    var seriesCategories: [Category] = []
    var live: [LiveStream] = []
    var movies: [Movie] = []
    var series: [Series] = []
    var summary = ""
    var liveIndex: [String: Int] = [:]
    var movieIndex: [String: Int] = [:]
    var seriesIndex: [String: Int] = [:]

    func live(_ id: String) -> LiveStream? { liveIndex[id].map { live[$0] } }
    func movie(_ id: String) -> Movie? { movieIndex[id].map { movies[$0] } }
    func series(_ id: String) -> Series? { seriesIndex[id].map { series[$0] } }
    func liveCategory(_ id: String) -> String { liveCategories.first { $0.id == id }?.name ?? "" }
    func movieCategory(_ id: String) -> String { movieCategories.first { $0.id == id }?.name ?? "" }

    /// Fills in the counts and lookup tables after the lists are set.
    mutating func index() {
        live.sort { $0.num < $1.num }
        Catalog.count(&liveCategories, live.map(\.categoryID))
        Catalog.count(&movieCategories, movies.map(\.categoryID))
        Catalog.count(&seriesCategories, series.map(\.categoryID))
        liveIndex = Dictionary(live.enumerated().map { ($1.id, $0) }, uniquingKeysWith: { a, _ in a })
        movieIndex = Dictionary(movies.enumerated().map { ($1.id, $0) }, uniquingKeysWith: { a, _ in a })
        seriesIndex = Dictionary(series.enumerated().map { ($1.id, $0) }, uniquingKeysWith: { a, _ in a })
    }

    private static func count(_ cats: inout [Category], _ ids: [String]) {
        var n: [String: Int] = [:]
        for id in ids { n[id, default: 0] += 1 }
        for i in cats.indices { cats[i].count = n[cats[i].id] ?? 0 }
    }
}

/// Turns user input like "example.com:8080/", or a pasted
/// "http://host/get.php?..." link, into "http://host:port".
func normalizeServer(_ input: String) -> String {
    var s = input.trimmingCharacters(in: .whitespacesAndNewlines)
    for marker in ["/player_api.php", "/get.php", "/live/"] {
        if let r = s.range(of: marker) {
            s = String(s[..<r.lowerBound])
        }
    }
    while s.hasSuffix("/") { s.removeLast() }
    return s.hasPrefix("http://") || s.hasPrefix("https://") ? s : "http://" + s
}

// MARK: - JSON helpers

func jsonString(_ v: Any?) -> String {
    switch v {
    case let s as String: return s.trimmingCharacters(in: .whitespaces)
    case let n as NSNumber: return n.stringValue
    default: return ""
    }
}

func jsonDouble(_ v: Any?) -> Double {
    switch v {
    case let n as NSNumber: return n.doubleValue
    case let s as String: return Double(s.trimmingCharacters(in: .whitespaces)) ?? 0
    default: return 0
    }
}

func jsonInt(_ v: Any?) -> Int {
    switch v {
    case let n as NSNumber: return n.intValue
    case let s as String: return Int(s.trimmingCharacters(in: .whitespaces)) ?? 0
    default: return 0
    }
}

/// First non-empty string of a backdrop field (a list or a single string).
func firstPicture(_ v: Any?) -> String {
    if let list = v as? [Any] {
        return list.lazy.map { jsonString($0) }.first { !$0.isEmpty } ?? ""
    }
    return jsonString(v)
}

func cleanSpaces(_ s: String) -> String {
    s.split(whereSeparator: \.isWhitespace).joined(separator: " ")
}

// MARK: - Fetching the catalog

private let lists = [
    "get_live_categories", "get_live_streams",
    "get_vod_categories", "get_vod_streams",
    "get_series_categories", "get_series",
]

/// Logs in, then loads the six lists: from disk when they are recent (and
/// `force` is off), otherwise from the server. If the server can't be
/// reached, older lists on disk are used.
func fetchCatalog(_ creds: Creds, force: Bool) async throws -> Catalog {
    let dir = creds.cacheDir
    try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    var account = ""
    var offline = false
    do {
        account = try await login(creds)
    } catch {
        let cached = lists.allSatisfy { FileManager.default.fileExists(atPath: dir.appendingPathComponent("\($0).json").path) }
        if !cached { throw error }
        offline = true
    }
    let texts = try await withThrowingTaskGroup(of: (Int, Data).self) { group in
        for (i, action) in lists.enumerated() {
            group.addTask {
                let file = dir.appendingPathComponent("\(action).json")
                let modified = (try? FileManager.default.attributesOfItem(atPath: file.path)[.modificationDate]) as? Date
                let fresh = modified.map { Date().timeIntervalSince($0) < catalogMaxAge } ?? false
                if offline || (fresh && !force), let data = try? Data(contentsOf: file) {
                    return (i, data)
                }
                let data = try await creds.apiData(action)
                try? data.write(to: file)
                return (i, data)
            }
        }
        var out = [Data](repeating: Data(), count: lists.count)
        for try await (i, data) in group { out[i] = data }
        return out
    }
    let arrays = texts.map { (try? JSONSerialization.jsonObject(with: $0)) as? [[String: Any]] ?? [] }
    var cat = Catalog()
    cat.liveCategories = parseCategories(arrays[0])
    cat.live = arrays[1].compactMap(parseLive)
    cat.movieCategories = parseCategories(arrays[2])
    cat.movies = arrays[3].compactMap(parseMovie)
    cat.seriesCategories = parseCategories(arrays[4])
    cat.series = arrays[5].compactMap(parseSeries)
    cat.index()
    let counts = "\(group(cat.live.count)) channels · \(group(cat.movies.count)) movies · \(group(cat.series.count)) series"
    if offline {
        cat.summary = "Offline, showing saved lists · \(counts)"
    } else {
        cat.summary = account.isEmpty ? counts : "\(counts) · \(account)"
    }
    return cat
}

/// Checks the login; returns a short account note ("max 1 connection").
func login(_ creds: Creds) async throws -> String {
    let info = try await creds.api(nil)
    guard let user = (info as? [String: Any])?["user_info"] as? [String: Any] else {
        throw AppError("Server did not return account info. Is this an Xtream Codes server?")
    }
    guard jsonString(user["auth"]) == "1" else {
        throw AppError("Login failed: check your username and password.")
    }
    let status = jsonString(user["status"])
    if !status.isEmpty && status != "Active" {
        throw AppError("Account \(status).")
    }
    switch jsonString(user["max_connections"]) {
    case "": return ""
    case "1": return "max 1 connection"
    case let n: return "max \(n) connections"
    }
}

/// 31174 -> "31,174".
func group(_ n: Int) -> String {
    let f = NumberFormatter()
    f.numberStyle = .decimal
    f.groupingSeparator = ","
    f.usesGroupingSeparator = true
    return f.string(from: NSNumber(value: n)) ?? "\(n)"
}

func parseCategories(_ arr: [[String: Any]]) -> [Category] {
    arr.map { Category(id: jsonString($0["category_id"]), name: cleanSpaces(jsonString($0["category_name"]))) }
        .filter { !$0.id.isEmpty }
}

func parseLive(_ s: [String: Any]) -> LiveStream? {
    let id = jsonString(s["stream_id"])
    guard !id.isEmpty else { return nil }
    let name = cleanSpaces(jsonString(s["name"]))
    let (title, quality) = channelTitle(name)
    let archive = jsonInt(s["tv_archive"]) == 1 ? max(jsonInt(s["tv_archive_duration"]), 1) : 0
    return LiveStream(
        id: id, num: max(jsonInt(s["num"]), 0), name: name, title: title, quality: quality,
        nameLC: name.lowercased(), categoryID: jsonString(s["category_id"]), icon: jsonString(s["stream_icon"]),
        epgID: jsonString(s["epg_channel_id"]), archiveDays: archive, added: jsonInt(s["added"]))
}

func parseMovie(_ s: [String: Any]) -> Movie? {
    let id = jsonString(s["stream_id"])
    guard !id.isEmpty else { return nil }
    let name = cleanSpaces(jsonString(s["name"]))
    let (prefix, rest) = splitPrefix(name)
    let (title, year) = splitYear(rest)
    var rating = jsonDouble(s["rating"])
    if rating <= 0 { rating = jsonDouble(s["rating_5based"]) * 2 }
    return Movie(
        id: id, title: title, year: year, nameLC: name.lowercased(), categoryID: jsonString(s["category_id"]),
        poster: jsonString(s["stream_icon"]), rating: rating, added: jsonInt(s["added"]),
        ext: jsonString(s["container_extension"]),
        is4K: prefix.contains("4K") || name.contains("4K") || name.contains("UHD"), trailer: jsonString(s["trailer"]))
}

func parseSeries(_ s: [String: Any]) -> Series? {
    let id = jsonString(s["series_id"])
    guard !id.isEmpty else { return nil }
    let name = cleanSpaces(jsonString(s["name"]))
    let (_, rest) = splitPrefix(name)
    var (title, year) = splitYear(rest)
    if year.isEmpty { year = String(jsonString(s["releaseDate"]).prefix(4)) }
    var rating = jsonDouble(s["rating"])
    if rating <= 0 { rating = jsonDouble(s["rating_5based"]) * 2 }
    return Series(
        id: id, title: title, year: year, nameLC: name.lowercased(), categoryID: jsonString(s["category_id"]),
        cover: jsonString(s["cover"]), backdrop: firstPicture(s["backdrop_path"]), plot: jsonString(s["plot"]),
        genre: jsonString(s["genre"]), rating: rating, lastModified: jsonInt(s["last_modified"]),
        trailer: jsonString(s["youtube_trailer"]))
}

// MARK: - Names

/// "AR-EG: Name" -> ("AR-EG", "Name"). Only short, uppercase prefixes count.
func splitPrefix(_ name: String) -> (String, String) {
    guard let r = name.range(of: ": ") else { return ("", name) }
    let prefix = String(name[..<r.lowerBound])
    let isTag = !prefix.isEmpty && prefix.count <= 10
        && prefix.allSatisfy { ($0.isASCII && ($0.isUppercase || $0.isNumber)) || "-|_ ".contains($0) }
    return isTag ? (prefix, String(name[r.upperBound...]).trimmingCharacters(in: .whitespaces)) : ("", name)
}

/// "Salt (2010)" -> ("Salt", "2010").
func splitYear(_ s: String) -> (String, String) {
    let chars = Array(s)
    guard chars.count >= 6 else { return (s, "") }
    for i in stride(from: chars.count - 6, through: 0, by: -1) {
        guard chars[i] == "(", chars[i + 5] == ")" else { continue }
        let digits = chars[(i + 1)...(i + 4)]
        guard digits.allSatisfy({ $0.isASCII && $0.isNumber }) else { continue }
        let year = String(digits)
        if year.hasPrefix("19") || year.hasPrefix("20") {
            let title = cleanSpaces(String(chars[..<i]) + " " + String(chars[(i + 6)...]))
            return (title, year)
        }
    }
    return (s, "")
}

/// Small capital / superscript letters providers use for quality marks.
private let superLetters: [Character: Character] = [
    "ᴬ": "A", "ᴮ": "B", "ᴰ": "D", "ᴱ": "E", "ᴳ": "G", "ᴴ": "H", "ᴵ": "I", "ᴶ": "J",
    "ᴷ": "K", "ᴸ": "L", "ᴹ": "M", "ᴺ": "N", "ᴼ": "O", "ᴾ": "P", "ᴿ": "R", "ᵀ": "T",
    "ᵁ": "U", "ⱽ": "V", "ᵂ": "W", "ˢ": "S", "ᶠ": "F", "ᶜ": "C", "ˣ": "X", "ʸ": "Y",
    "⁰": "0", "¹": "1", "²": "2", "³": "3", "⁴": "4", "⁵": "5", "⁶": "6", "⁷": "7",
    "⁸": "8", "⁹": "9", "ᵖ": "P", "ˡ": "L", "ʰ": "H", "ᵈ": "D", "ᵏ": "K",
]

/// "AR: MBC 1 ᴴᴰ" -> ("MBC 1", "HD"). Quality marks are the superscript
/// words and trailing HD / FHD / 4K style words.
func channelTitle(_ name: String) -> (String, String) {
    let (_, rest) = splitPrefix(name)
    var words: [String] = []
    var marks: [String] = []
    for word in rest.split(whereSeparator: \.isWhitespace).map(String.init) {
        let sup = String(word.compactMap { superLetters[$0] })
        if !sup.isEmpty && sup.count * 2 >= word.count {
            marks.append(sup)
        } else {
            words.append(String(word.filter { superLetters[$0] == nil }))
        }
    }
    let trailing: Set<String> = ["HD", "FHD", "UHD", "4K", "SD", "HEVC", "H265", "RAW", "LQ", "60FPS"]
    while let last = words.last, trailing.contains(last.uppercased()) {
        marks.append(last.uppercased())
        words.removeLast()
    }
    var quality: [String] = []
    for m in marks {
        let q: String
        if m.contains("4K") || m.contains("UHD") { q = "4K" }
        else if m.contains("FHD") { q = "FHD" }
        else if m.contains("HD") { q = "HD" }
        else if m.contains("SD") || m.contains("LQ") { q = "SD" }
        else if m.contains("RAW") { q = "RAW" }
        else { continue }
        if !quality.contains(q) { quality.append(q) }
    }
    let title = words.joined(separator: " ")
    return (title.trimmingCharacters(in: .whitespaces).isEmpty ? rest : title, quality.joined(separator: " · "))
}

// MARK: - Movie and series details

struct VodInfo: Equatable {
    var plot = ""
    var genre = ""
    var durationSecs = 0
    var backdrop = ""
    var trailer = ""
    var cast = ""
    var ext = ""
}

func fetchVodInfo(_ creds: Creds, id: String) async throws -> VodInfo {
    let v = try await creds.api("get_vod_info", extra: [("vod_id", id)]) as? [String: Any] ?? [:]
    let info = v["info"] as? [String: Any] ?? [:]
    var duration = jsonInt(info["duration_secs"])
    if duration == 0 { duration = jsonInt(info["episode_run_time"]) * 60 }
    let plot = jsonString(info["plot"])
    let cast = jsonString(info["cast"])
    return VodInfo(
        plot: plot.isEmpty ? jsonString(info["description"]) : plot,
        genre: jsonString(info["genre"]), durationSecs: duration, backdrop: firstPicture(info["backdrop_path"]),
        trailer: jsonString(info["youtube_trailer"]), cast: cast.isEmpty ? jsonString(info["actors"]) : cast,
        ext: jsonString((v["movie_data"] as? [String: Any])?["container_extension"]))
}

struct Episode: Identifiable, Equatable {
    let id: String
    var season: Int
    let num: Int
    let title: String
    let ext: String
    let durationSecs: Int
    let plot: String
    let image: String
}

struct SeriesInfo: Equatable {
    /// Seasons in order, each with its episodes in order.
    var seasons: [(Int, [Episode])] = []

    static func == (a: SeriesInfo, b: SeriesInfo) -> Bool {
        a.seasons.map(\.0) == b.seasons.map(\.0) && a.seasons.map(\.1) == b.seasons.map(\.1)
    }

    private var all: [Episode] { seasons.flatMap(\.1) }

    func episode(_ id: String) -> Episode? { all.first { $0.id == id } }
    func first() -> Episode? { all.first }

    /// The episode after `id`, moving on to the next season.
    func next(after id: String) -> Episode? {
        let list = all
        guard let i = list.firstIndex(where: { $0.id == id }), i + 1 < list.count else { return nil }
        return list[i + 1]
    }

    /// The episode before `id`, going back into the previous season.
    func before(_ id: String) -> Episode? {
        let list = all
        guard let i = list.firstIndex(where: { $0.id == id }), i > 0 else { return nil }
        return list[i - 1]
    }
}

func fetchSeriesInfo(_ creds: Creds, id: String) async throws -> SeriesInfo {
    let v = try await creds.api("get_series_info", extra: [("series_id", id)]) as? [String: Any] ?? [:]
    return parseSeriesInfo(v)
}

func parseSeriesInfo(_ v: [String: Any]) -> SeriesInfo {
    var seasons: [(Int, [Episode])] = []
    func add(_ season: Int, _ list: [[String: Any]]) {
        var eps: [Episode] = list.compactMap { e in
            let id = jsonString(e["id"])
            guard !id.isEmpty else { return nil }
            let info = e["info"] as? [String: Any] ?? [:]
            let num = max(jsonInt(e["episode_num"]), 0)
            return Episode(
                id: id, season: max(jsonInt(e["season"]), 0), num: num,
                title: episodeTitle(jsonString(e["title"]), num: num), ext: jsonString(e["container_extension"]),
                durationSecs: max(jsonInt(info["duration_secs"]), 0), plot: jsonString(info["plot"]),
                image: jsonString(info["movie_image"]))
        }
        eps.sort { $0.num < $1.num }
        for i in eps.indices where eps[i].season == 0 { eps[i].season = season }
        if !eps.isEmpty { seasons.append((season, eps)) }
    }
    if let map = v["episodes"] as? [String: Any] {
        for (k, list) in map {
            add(Int(k.trimmingCharacters(in: .whitespaces)) ?? 0, list as? [[String: Any]] ?? [])
        }
    } else if let arr = v["episodes"] as? [Any] {
        // Some servers send a list of seasons, each a list of episodes.
        for (i, item) in arr.enumerated() {
            let list = item as? [[String: Any]] ?? []
            let s = list.first.map { jsonInt($0["season"]) } ?? 0
            add(s > 0 ? s : i + 1, list)
        }
    }
    seasons.sort { $0.0 < $1.0 }
    return SeriesInfo(seasons: seasons)
}

/// "Show (2016) - S01E01 - Frightened Corpse" -> "Frightened Corpse".
func episodeTitle(_ raw: String, num: Int) -> String {
    let parts = raw.components(separatedBy: " - ")
    if let i = parts.firstIndex(where: { isEpisodeCode($0.trimmingCharacters(in: .whitespaces)) }) {
        let rest = parts[(i + 1)...].joined(separator: " - ").trimmingCharacters(in: .whitespaces)
        return rest.isEmpty ? "Episode \(num)" : rest
    }
    let t = raw.trimmingCharacters(in: .whitespaces)
    return t.isEmpty ? "Episode \(num)" : t
}

private func isEpisodeCode(_ s: String) -> Bool {
    let b = Array(s.uppercased())
    return b.count >= 4 && b[0] == "S" && b.contains("E") && b[1].isNumber
}
