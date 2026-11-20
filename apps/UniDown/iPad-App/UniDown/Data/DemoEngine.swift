import Foundation

/// Launch arguments used by CI screenshots and the smoke test:
///   -AppDemo -AppScreen <home|loading|results|mixed|error|downloading>  [-AppLandscape]
///   -AppSmoke   (runs real extractions and writes Documents/smoke.json)
enum LaunchOptions {
    static let arguments = ProcessInfo.processInfo.arguments
    static var isDemo: Bool { arguments.contains("-AppDemo") }
    static var isLandscapeDemo: Bool { arguments.contains("-AppLandscape") }
    static var isSmoke: Bool { arguments.contains("-AppSmoke") }
    static var screen: String {
        guard let i = arguments.firstIndex(of: "-AppScreen"), i + 1 < arguments.count else { return "home" }
        return arguments[i + 1]
    }
}

/// Mock engine with canned results, so every screen can be rendered without network.
final class DemoEngine: MediaEngine {
    static func sample(mixed: Bool) -> AnalyzeResult {
        let q = [QualityOption(id: 0, label: "Best"), QualityOption(id: 1, label: "1080p"),
                 QualityOption(id: 2, label: "720p"), QualityOption(id: 3, label: "480p")]
        let orig = [QualityOption(id: 0, label: "Original")]
        if !mixed {
            return AnalyzeResult(
                token: "demo", platform: "youtube",
                title: "Golden hour over the dunes: a 4K timelapse of the desert at sunset",
                author: "Desert Skies",
                items: [MediaItem(index: 0, kind: "video", preview: Preview(url: "demo:0", headers: [:]),
                                  width: 1920, height: 1080, duration: 214, qualities: q)])
        }
        var items: [MediaItem] = []
        for i in 0..<7 {
            let video = i % 3 == 0
            items.append(MediaItem(index: i, kind: video ? "video" : "image",
                                   preview: Preview(url: "demo:\(i)", headers: [:]),
                                   width: video ? 1080 : 1440, height: video ? 1920 : 1800,
                                   duration: video ? Double(15 + i * 7) : nil,
                                   qualities: video ? Array(q.prefix(3)) : orig))
        }
        return AnalyzeResult(token: "demo", platform: "instagram",
                             title: "Weekend in the mountains 🏔️ swipe for the sunrise",
                             author: "trail.notes", items: items)
    }

    func analyze(_ url: String) async throws -> AnalyzeResult {
        try await Task.sleep(nanoseconds: 600_000_000)
        if url.contains("error") {
            throw EngineError("Couldn't find downloadable media at that link. Make sure the post is public and the URL is correct.")
        }
        return Self.sample(mixed: !url.contains("youtube"))
    }

    func download(token: String, item: MediaItem, quality: Int,
                  progress: @escaping @Sendable (DownloadProgress) -> Void) async throws -> DownloadedFile {
        for step in 1...20 {
            try await Task.sleep(nanoseconds: 100_000_000)
            progress(DownloadProgress(got: Int64(step) * 400_000, total: 8_000_000))
        }
        throw EngineError("Demo mode: nothing to save.")
    }
}
