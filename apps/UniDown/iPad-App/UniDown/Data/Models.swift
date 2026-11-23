import Foundation
import SwiftUI

// MARK: - Analyze payload (same shape as the server's /api/analyze response)

struct AnalyzeResult: Decodable, Equatable {
    let token: String
    let platform: String
    let title: String
    let author: String?
    let items: [MediaItem]

    var videos: [MediaItem] { items.filter(\.isVideo) }
    var images: [MediaItem] { items.filter { !$0.isVideo } }
    var hasBothKinds: Bool { !videos.isEmpty && !images.isEmpty }

    /// "Found 2 videos and 1 image."
    var foundMessage: String {
        let v = videos.count, im = images.count
        var parts: [String] = []
        if v > 0 { parts.append("\(v) video\(v > 1 ? "s" : "")") }
        if im > 0 { parts.append("\(im) image\(im > 1 ? "s" : "")") }
        return "Found \(parts.joined(separator: " and "))."
    }
}

struct MediaItem: Decodable, Equatable, Identifiable {
    let index: Int
    let kind: String
    let preview: Preview?
    let width: Int?
    let height: Int?
    let duration: Double?
    let qualities: [QualityOption]

    var id: Int { index }
    var isVideo: Bool { kind == "video" }
    /// The highest resolution (the list comes highest first); selected by default.
    var defaultQuality: Int { qualities.first?.id ?? 0 }

    var dimsLabel: String { dimsLabel(probed: nil) }

    /// "1920×1080". Videos without a reported size fall back to the best
    /// quality's label ("1080p"); images to a size probed from the file.
    func dimsLabel(probed: PixelSize?) -> String {
        if let w = width, let h = height, w > 0, h > 0 { return "\(w)×\(h)" }
        if let p = probed { return "\(p.width)×\(p.height)" }
        if isVideo, let label = qualities.lazy.compactMap({ $0.label.firstMatch(of: #/\d{3,4}p/#) }).first {
            return String(label.output)
        }
        return isVideo ? "Video" : "Image"
    }

    /// The image's size isn't known yet and can be read from the file.
    var needsSizeProbe: Bool { !isVideo && !((width ?? 0) > 0 && (height ?? 0) > 0) }
}

struct PixelSize: Decodable, Equatable {
    let width: Int
    let height: Int
}

struct Preview: Decodable, Equatable {
    let url: String
    let headers: [String: String]
}

struct QualityOption: Decodable, Equatable, Identifiable {
    let id: Int
    let label: String
}

enum MediaFilter: String, CaseIterable {
    case all, video, image
}

// MARK: - Platforms (mirrors PLATFORMS in Web-App/static/app.js)

struct PlatformInfo {
    let key: String
    let name: String
    let color: Color
}

enum Platforms {
    private static let table: [(PlatformInfo, String)] = [
        (PlatformInfo(key: "tiktok", name: "TikTok", color: Theme.accent), #"(^|\.)tiktok\.com$"#),
        (PlatformInfo(key: "instagram", name: "Instagram", color: Theme.accent), #"(^|\.)(instagram\.com|instagr\.am)$"#),
        (PlatformInfo(key: "facebook", name: "Facebook", color: Theme.accent), #"(^|\.)(facebook\.com|fb\.watch|fb\.com|fb\.me)$"#),
        (PlatformInfo(key: "x", name: "X", color: Theme.accent), #"(^|\.)(x\.com|twitter\.com|t\.co|fxtwitter\.com|vxtwitter\.com|fixupx\.com)$"#),
        (PlatformInfo(key: "snapchat", name: "Snapchat", color: Theme.accent), #"(^|\.)snapchat\.com$"#),
        (PlatformInfo(key: "youtube", name: "YouTube", color: Theme.accent), #"(^|\.)(youtube\.com|youtu\.be|youtube-nocookie\.com)$"#),
        (PlatformInfo(key: "pinterest", name: "Pinterest", color: Theme.accent), #"(^|\.)(pinterest\.(com|[a-z]{2}|co\.[a-z]{2}|com\.[a-z]{2})|pin\.it)$"#),
    ]

    static let all: [(PlatformInfo, NSRegularExpression)] = table.map { entry in
        (entry.0, try! NSRegularExpression(pattern: entry.1))
    }

    static let web = PlatformInfo(key: "web", name: "Website", color: Theme.accent)

    static func info(for key: String) -> PlatformInfo {
        all.first { $0.0.key == key }?.0 ?? (key == "web" ? web : PlatformInfo(key: key, name: key, color: Theme.accent))
    }

    static func match(host: String) -> PlatformInfo? {
        let range = NSRange(host.startIndex..., in: host)
        return all.first { $0.1.firstMatch(in: host, range: range) != nil }?.0
    }
}

// MARK: - Link helpers (mirrors extractUrl / detect in Web-App/static/app.js)

enum LinkText {
    private static let urlPattern = try! NSRegularExpression(pattern: #"https?://\S+"#)

    /// Pulls the first URL out of pasted text, adding https:// when missing.
    static func extractURL(_ text: String) -> String {
        let range = NSRange(text.startIndex..., in: text)
        var u: String
        if let m = urlPattern.firstMatch(in: text, range: range), let r = Range(m.range, in: text) {
            u = String(text[r])
        } else {
            u = text
        }
        u = u.trimmingCharacters(in: .whitespacesAndNewlines)
        if !u.isEmpty, u.range(of: #"^https?://"#, options: [.regularExpression, .caseInsensitive]) == nil {
            u = "https://" + u
        }
        return u
    }

    /// Returns the platform key ("web" for ordinary pages) or nil for an invalid URL.
    static func detect(_ text: String) -> String? {
        let candidate = extractURL(text)
        // Like the browser's URL parser: text with spaces or other invalid characters is not a link
        // (iOS 17's URLComponents would otherwise percent-encode it silently).
        guard candidate.rangeOfCharacter(from: .whitespacesAndNewlines) == nil,
              let comps = URLComponents(string: candidate, encodingInvalidCharacters: false),
              let scheme = comps.scheme?.lowercased(), scheme == "http" || scheme == "https",
              let host = comps.host?.lowercased(), !host.isEmpty,
              host.range(of: #"^[a-z0-9.\-\[\]:]+$"#, options: .regularExpression) != nil
        else { return nil }
        return Platforms.match(host: host)?.key ?? "web"
    }
}

// MARK: - Formatting

enum Format {
    static func duration(_ seconds: Double?) -> String {
        guard let seconds, seconds > 0 else { return "" }
        let s = Int(seconds.rounded())
        return "\(s / 60):" + String(format: "%02d", s % 60)
    }

    static func bytes(_ n: Int64) -> String {
        guard n > 0 else { return "" }
        let units = ["B", "KB", "MB", "GB"]
        var value = Double(n)
        var i = 0
        while value >= 1024, i < units.count - 1 { value /= 1024; i += 1 }
        return String(format: i == 0 ? "%.0f %@" : "%.1f %@", value, units[i])
    }
}

// MARK: - Engine

struct DownloadProgress: Equatable {
    var got: Int64 = 0
    var total: Int64 = 0
    var part = 1
    var parts = 1

    /// Overall fraction across all parts (video + audio), or nil if unknown.
    var fraction: Double? {
        guard total > 0 else { return nil }
        let partFraction = min(1, Double(got) / Double(total))
        return (Double(part - 1) + partFraction) / Double(max(parts, 1))
    }
}

enum SavedKind { case image, video }

struct DownloadedFile {
    let url: URL
    let kind: SavedKind
}

struct EngineError: LocalizedError, Equatable {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

protocol MediaEngine: AnyObject {
    func analyze(_ url: String) async throws -> AnalyzeResult
    /// Reads an image's pixel size from its file header (nil if unknown).
    func imageSize(token: String, index: Int) async -> PixelSize?
    func download(token: String, item: MediaItem, quality: Int,
                  progress: @escaping @Sendable (DownloadProgress) -> Void) async throws -> DownloadedFile
}

extension MediaEngine {
    func imageSize(token: String, index: Int) async -> PixelSize? { nil }
}
