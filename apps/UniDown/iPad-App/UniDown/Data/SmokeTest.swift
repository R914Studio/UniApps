import Foundation

/// `-AppSmoke`: runs real extractions inside the app (simulator in CI) and writes
/// Documents/smoke.json, so the embedded Python, yt-dlp, gallery-dl, the
/// JavaScriptCore challenge solver and the AVFoundation merge are exercised end to end.
enum SmokeTest {
    static let urls = [
        "https://www.youtube.com/watch?v=jNQXAC9IVRw",  // YouTube: JS challenges + separate video/audio merge
        "https://commons.wikimedia.org/wiki/File:Example.jpg",  // generic web page scanner
    ]

    static func run() {
        Task.detached(priority: .userInitiated) {
            let engine = PythonEngine.shared
            var report: [String: Any] = ["started": Date().description]
            report["selftest"] = (try? await engine.diagnostics("selftest")) ?? "failed"
            var results: [[String: Any]] = []
            for url in urls {
                var entry: [String: Any] = ["url": url]
                let start = Date()
                do {
                    let r = try await engine.analyze(url)
                    entry["platform"] = r.platform
                    entry["title"] = r.title
                    entry["items"] = r.items.map { "\($0.kind) \($0.dimsLabel) [\($0.qualities.map(\.label).joined(separator: ","))]" }
                    if let first = r.items.first {
                        // Download the smallest listed quality to keep CI fast.
                        let q = first.qualities.count > 1 ? first.qualities.count - 1 : 0
                        let file = try await engine.download(token: r.token, item: first, quality: q) { _ in }
                        let size = (try? FileManager.default.attributesOfItem(atPath: file.url.path)[.size] as? Int) ?? 0
                        entry["download"] = "\(file.url.lastPathComponent) \(size) bytes"
                        try? FileManager.default.removeItem(at: file.url.deletingLastPathComponent())
                    }
                    entry["ok"] = true
                } catch {
                    entry["ok"] = false
                    entry["error"] = error.localizedDescription
                }
                entry["seconds"] = Int(Date().timeIntervalSince(start))
                results.append(entry)
                write(report, results)
            }
            report["logs"] = (try? await engine.diagnostics("logs")) ?? ""
            report["finished"] = true
            write(report, results)
        }
    }

    private static func write(_ report: [String: Any], _ results: [[String: Any]]) {
        var report = report
        report["results"] = results
        guard let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first,
              let data = try? JSONSerialization.data(withJSONObject: report, options: [.prettyPrinted, .sortedKeys])
        else { return }
        try? data.write(to: dir.appendingPathComponent("smoke.json"), options: .atomic)
    }
}
