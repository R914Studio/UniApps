import Foundation

// The TV guide: the provider's whole XMLTV file (xmltv.php), downloaded in
// the background, kept on disk for a few hours and looked up per channel.
// Port of the Windows app's epg.rs.

/// The guide on disk is used again for this long.
let guideMaxAge: TimeInterval = 6 * 3600
/// Programmes that ended longer ago than this are dropped while parsing.
private let keepPastSecs = 8 * 86400

struct Programme: Equatable, Identifiable {
    /// Unix seconds.
    let start: Int
    let stop: Int
    let title: String
    let desc: String
    /// Start in the server's own time, as catch-up URLs want it: "YYYY-MM-DD:HH-MM".
    let startServer: String

    var id: Int { start }
    var minutes: Int { (stop - start + 59) / 60 }

    /// How far into the programme `now` is, 0...1.
    func progress(_ now: Int) -> Double {
        guard stop > start else { return 0 }
        return min(max(Double(now - start) / Double(stop - start), 0), 1)
    }
}

struct Guide {
    /// Programmes per channel id (lowercase), sorted by start.
    var byChannel: [String: [Programme]] = [:]

    func programmes(_ epgID: String) -> [Programme] {
        epgID.isEmpty ? [] : byChannel[epgID.lowercased()] ?? []
    }

    var channels: Int { byChannel.count }
}

func nowSecs() -> Int { Int(Date().timeIntervalSince1970) }

/// Loads the guide from disk if recent (unless `force`), else downloads it.
func fetchGuide(_ creds: Creds, force: Bool) async throws -> Guide {
    let file = creds.cacheDir.appendingPathComponent("xmltv.xml")
    let modified = (try? FileManager.default.attributesOfItem(atPath: file.path)[.modificationDate]) as? Date
    let fresh = modified.map { Date().timeIntervalSince($0) < guideMaxAge } ?? false
    var data: Data
    if fresh && !force, let saved = try? Data(contentsOf: file) {
        data = saved
    } else {
        do {
            guard let url = creds.xmltvURL else { throw AppError("Bad server address.") }
            data = try await download(url)
            try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try? data.write(to: file)
        } catch {
            // Offline: an old guide is better than none.
            guard let saved = try? Data(contentsOf: file) else { throw error }
            data = saved
        }
    }
    let now = nowSecs()
    return await Task.detached(priority: .utility) { parseXMLTV(data, now: now) }.value
}

/// Reads XMLTV programmes (ending after `now` minus a week or so).
func parseXMLTV(_ data: Data, now: Int) -> Guide {
    let reader = XMLTVReader(oldest: now - keepPastSecs)
    let parser = XMLParser(data: data)
    parser.delegate = reader
    parser.parse()
    var guide = Guide(byChannel: reader.byChannel)
    for (k, list) in guide.byChannel {
        var seen = Set<Int>()
        guide.byChannel[k] = list.sorted { $0.start < $1.start }.filter { seen.insert($0.start).inserted }
    }
    return guide
}

private final class XMLTVReader: NSObject, XMLParserDelegate {
    let oldest: Int
    var byChannel: [String: [Programme]] = [:]
    private var current: (channel: String, start: Int, stop: Int, startServer: String)?
    private var title = ""
    private var desc = ""
    private enum Field { case none, title, desc }
    private var field = Field.none

    init(oldest: Int) { self.oldest = oldest }

    func parser(_ parser: XMLParser, didStartElement name: String, namespaceURI: String?, qualifiedName: String?,
                attributes: [String: String] = [:]) {
        switch name {
        case "programme":
            title = ""
            desc = ""
            if let start = attributes["start"], let s = xmltvTime(start), let t = attributes["stop"].flatMap(xmltvTime), t > oldest {
                current = ((attributes["channel"] ?? "").lowercased(), s, t, serverTime(start))
            } else {
                current = nil
            }
        case "title" where current != nil && title.isEmpty: field = .title
        case "desc" where current != nil && desc.isEmpty: field = .desc
        default: break
        }
    }

    func parser(_ parser: XMLParser, foundCharacters string: String) {
        switch field {
        case .title: title += string
        case .desc: desc += string
        case .none: break
        }
    }

    func parser(_ parser: XMLParser, foundCDATA data: Data) {
        self.parser(parser, foundCharacters: String(decoding: data, as: UTF8.self))
    }

    func parser(_ parser: XMLParser, didEndElement name: String, namespaceURI: String?, qualifiedName: String?) {
        switch name {
        case "title", "desc": field = .none
        case "programme":
            if let c = current {
                byChannel[c.channel, default: []].append(Programme(
                    start: c.start, stop: c.stop, title: title.trimmingCharacters(in: .whitespacesAndNewlines),
                    desc: desc.trimmingCharacters(in: .whitespacesAndNewlines), startServer: c.startServer))
            }
            current = nil
        default: break
        }
    }
}

/// "20261118010000 +0100" -> Unix seconds.
func xmltvTime(_ s: String) -> Int? {
    let t = s.trimmingCharacters(in: .whitespaces)
    let chars = Array(t)
    guard chars.count >= 14, chars[0..<14].allSatisfy({ $0.isASCII && $0.isNumber }) else { return nil }
    func n(_ a: Int, _ b: Int) -> Int { Int(String(chars[a..<b]))! }
    var secs = daysFromCivil(n(0, 4), n(4, 6), n(6, 8)) * 86400 + n(8, 10) * 3600 + n(10, 12) * 60 + n(12, 14)
    let tz = String(chars[14...]).trimmingCharacters(in: .whitespaces)
    let tzc = Array(tz)
    if tzc.count == 5, tzc[0] == "+" || tzc[0] == "-", let h = Int(String(tzc[1...2])), let m = Int(String(tzc[3...4])) {
        let off = h * 3600 + m * 60
        secs -= tzc[0] == "-" ? -off : off
    }
    return secs
}

/// "20261118010000 +0100" -> "2026-11-18:01-00".
func serverTime(_ s: String) -> String {
    let c = Array(s)
    guard c.count >= 12 else { return "" }
    let p = { (a: Int, b: Int) in String(c[a..<b]) }
    return "\(p(0, 4))-\(p(4, 6))-\(p(6, 8)):\(p(8, 10))-\(p(10, 12))"
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
func daysFromCivil(_ y0: Int, _ m: Int, _ d: Int) -> Int {
    let y = m <= 2 ? y0 - 1 : y0
    let era = (y >= 0 ? y : y - 399) / 400
    let yoe = y - era * 400
    let mp = (m + 9) % 12
    let doy = (153 * mp + 2) / 5 + d - 1
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
    return era * 146097 + doe - 719468
}
