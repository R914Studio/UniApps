import SwiftUI
import UIKit

/// State of one download button (card or bulk), like the .busy/.done/.failed classes in app.js.
enum ButtonState: Equatable {
    case idle
    case busy(label: String, fraction: Double?)
    case done(String)
    case failed(String)

    var isBusy: Bool { if case .busy = self { return true } else { return false } }
}

/// All app state (the native counterpart of Web-App/static/app.js).
@MainActor
final class AppModel: ObservableObject {
    @Published var input = ""
    @Published var status = ""
    @Published var statusIsError = false
    @Published var isLoading = false
    @Published var result: AnalyzeResult?
    @Published var filter: MediaFilter = .all
    @Published var buttons: [String: ButtonState] = [:]
    @Published var selectedQuality: [Int: Int] = [:]
    /// Image sizes read from the files when the source didn't report them.
    @Published var probedSizes: [Int: PixelSize] = [:]

    let engine: MediaEngine
    private var lastAnalyzed = ""
    private var generation = 0
    private var resetTasks: [String: Task<Void, Never>] = [:]

    init(engine: MediaEngine) {
        self.engine = engine
    }

    // MARK: Status

    func setStatus(_ message: String, error: Bool = false) {
        status = message
        statusIsError = error
    }

    // MARK: Analyze

    func analyze(_ raw: String) {
        let url = LinkText.extractURL(raw)
        guard !url.isEmpty, url != "https://" else { return }
        guard let platform = LinkText.detect(url) else {
            setStatus("Please paste a valid HTTP or HTTPS URL.", error: true)
            return
        }
        generation += 1
        let gen = generation
        lastAnalyzed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        isLoading = true
        result = nil
        setStatus("Checking \(Platforms.info(for: platform).name) link…")

        Task {
            do {
                let r = try await engine.analyze(url)
                guard gen == generation else { return }
                show(r)
            } catch {
                guard gen == generation else { return }
                setStatus(error.localizedDescription, error: true)
                UINotificationFeedbackGenerator().notificationOccurred(.error)
            }
            if gen == generation { isLoading = false }
        }
    }

    func show(_ r: AnalyzeResult) {
        resetTasks.values.forEach { $0.cancel() }
        resetTasks = [:]
        buttons = [:]
        selectedQuality = [:]
        probedSizes = [:]
        filter = .all
        result = r
        setStatus(r.foundMessage)
    }

    /// Called whenever the text box changes: a paste (a jump of more than one
    /// character) that contains a link is checked right away, like the web app.
    func inputChanged(from old: String, to new: String) {
        guard new.count - old.count > 1 else { return }
        let trimmed = new.trimmingCharacters(in: .whitespacesAndNewlines)
        if LinkText.detect(new) != nil, trimmed != lastAnalyzed {
            analyze(new)
        }
    }

    func pasteFromClipboard() {
        guard let text = UIPasteboard.general.string, !text.isEmpty else {
            setStatus("Tap the box above and choose Paste.")
            return
        }
        input = LinkText.extractURL(text)
        analyze(input)
    }

    func clear() {
        input = ""
        setStatus("")
    }

    // MARK: Downloads

    func state(_ key: String) -> ButtonState { buttons[key] ?? .idle }

    static func cardKey(_ index: Int) -> String { "card-\(index)" }
    static func bulkKey(_ filter: MediaFilter) -> String { "bulk-\(filter.rawValue)" }

    func qualityChanged(for item: MediaItem, to q: Int) {
        selectedQuality[item.index] = q
        let key = Self.cardKey(item.index)
        if !state(key).isBusy { buttons[key] = .idle }
    }

    func quality(for item: MediaItem) -> Int { selectedQuality[item.index] ?? item.defaultQuality }

    func downloadItem(_ item: MediaItem) {
        Task { await runDownload(key: Self.cardKey(item.index), jobs: [(item, quality(for: item))]) }
    }

    /// Fills in an image's resolution when the source didn't report it.
    func probeSize(_ item: MediaItem) async {
        guard item.needsSizeProbe, probedSizes[item.index] == nil, let token = result?.token else { return }
        if let size = await engine.imageSize(token: token, index: item.index), result?.token == token {
            probedSizes[item.index] = size
        }
    }

    func downloadAll(_ filter: MediaFilter) {
        guard let result else { return }
        let items = result.items.filter { filter == .all || $0.kind == filter.rawValue }
        Task { await runDownload(key: Self.bulkKey(filter), jobs: items.map { ($0, $0.defaultQuality) }) }
    }

    private func runDownload(key: String, jobs: [(MediaItem, Int)]) async {
        guard let result, !state(key).isBusy, !jobs.isEmpty else { return }
        resetTasks[key]?.cancel()
        buttons[key] = .busy(label: "Preparing…", fraction: nil)
        UIImpactFeedbackGenerator(style: .light).impactOccurred()

        var files: [DownloadedFile] = []
        do {
            for (n, job) in jobs.enumerated() {
                let prefix = jobs.count > 1 ? "\(n + 1)/\(jobs.count) · " : ""
                let file = try await engine.download(token: result.token, item: job.0, quality: job.1) { p in
                    Task { @MainActor [weak self] in
                        guard let self, self.state(key).isBusy else { return }
                        if let f = p.fraction {
                            self.buttons[key] = .busy(label: "\(prefix)Downloading \(Int((f * 100).rounded()))%", fraction: f)
                        } else {
                            let got = Format.bytes(p.got)
                            self.buttons[key] = .busy(label: "\(prefix)Downloading \(got)", fraction: nil)
                        }
                    }
                }
                files.append(file)
            }
        } catch {
            setStatus(error.localizedDescription, error: true)
            finish(key, .failed("Failed, retry"))
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            return
        }

        buttons[key] = .busy(label: "Saving…", fraction: 1)
        do {
            try await PhotoSaver.save(files)
            finish(key, .done("Saved ✓"))
            UINotificationFeedbackGenerator().notificationOccurred(.success)
            cleanUp(files)
        } catch {
            // Photos refused (permission or format): offer the files through the share sheet.
            if case let e as EngineError = error { setStatus(e.message, error: true) }
            ShareSheet.present(files.map(\.url))
            finish(key, .done("Shared ✓"))
        }
    }

    private func finish(_ key: String, _ state: ButtonState) {
        buttons[key] = state
        resetTasks[key]?.cancel()
        resetTasks[key] = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 3_500_000_000)
            guard !Task.isCancelled, let self, !self.state(key).isBusy else { return }
            self.buttons[key] = .idle
        }
    }

    private func cleanUp(_ files: [DownloadedFile]) {
        for file in files {
            try? FileManager.default.removeItem(at: file.url.deletingLastPathComponent())
        }
    }

    // MARK: Demo screens

    func applyDemoScreen(_ screen: String) {
        switch screen {
        case "loading":
            input = "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
            isLoading = true
            setStatus("Checking YouTube link…")
        case "results":
            input = "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
            show(DemoEngine.sample(mixed: false))
        case "mixed":
            input = "https://www.instagram.com/p/C0ffee12345/"
            show(DemoEngine.sample(mixed: true))
        case "downloading":
            input = "https://www.instagram.com/p/C0ffee12345/"
            show(DemoEngine.sample(mixed: true))
            buttons[Self.cardKey(0)] = .busy(label: "Downloading 42%", fraction: 0.42)
            buttons[Self.cardKey(1)] = .done("Saved ✓")
            buttons[Self.cardKey(2)] = .failed("Failed, retry")
            buttons[Self.bulkKey(.video)] = .busy(label: "1/3 · Preparing…", fraction: nil)
            selectedQuality[3] = 2
        case "error":
            input = "https://www.instagram.com/p/private-post/"
            setStatus("This post can't be fetched without logging in (common for Instagram photo posts). Videos and Reels usually work.", error: true)
        default:
            break
        }
        lastAnalyzed = input  // the text box change below must not re-analyze
    }
}
