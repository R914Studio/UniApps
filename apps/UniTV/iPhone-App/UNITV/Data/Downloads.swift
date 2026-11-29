import Foundation
import UIKit

// Movies and episodes saved on the iPhone to watch offline. Downloads run in
// a background URL session (they go on when the app is in the background),
// one at a time since providers usually allow a single connection. A
// paused or dropped download continues from where it stopped when the
// server allows it (resume data is kept next to the file).

struct DownloadItem: Codable, Identifiable, Equatable {
    enum Kind: String, Codable { case movie, episode }
    enum State: String, Codable { case queued, downloading, paused, done, failed }

    /// Same as the watch-progress key: "m:<id>" or "e:<id>".
    let id: String
    let kind: Kind
    let mediaID: String
    var title: String
    /// Movies: year and category. Episodes: the episode's own title.
    var subtitle: String
    var image: String
    var seriesID = ""
    var seriesTitle = ""
    var season = 0
    var episode = 0
    var durationSecs = 0
    let remoteURL: String
    var fileName: String
    var state: State = .queued
    var received: Int64 = 0
    var total: Int64 = 0
    var added = Date()
    var error = ""

    var fraction: Double { total > 0 ? Double(received) / Double(total) : 0 }
}

final class DownloadManager: NSObject, ObservableObject, URLSessionDownloadDelegate {
    static let shared = DownloadManager()
    static let sessionID = "com.r914studio.unitv.downloads"

    @Published private(set) var items: [DownloadItem] = []
    /// Called when iOS woke the app for finished background downloads.
    var backgroundCompletion: (() -> Void)?

    private lazy var session: URLSession = {
        let config = URLSessionConfiguration.background(withIdentifier: Self.sessionID)
        config.httpMaximumConnectionsPerHost = 1
        config.isDiscretionary = false
        config.sessionSendsLaunchEvents = true
        config.httpAdditionalHeaders = ["User-Agent": "UNITV/0.2"]
        return URLSession(configuration: config, delegate: self, delegateQueue: nil)
    }()
    private var lastPublished: [String: Double] = [:]
    /// Automatic tries so far per download (after server errors / drops).
    private var autoTries: [String: Int] = [:]
    /// Paused by the user: no automatic resuming.
    private var pausedByUser: Set<String> = []
    /// Paused because something started playing online (one connection).
    private var heldForPlayback: Set<String> = []
    private let maxAutoTries = 5

    static var folder: URL {
        let dir = appSupportFile("Downloads")
        if !FileManager.default.fileExists(atPath: dir.path) {
            try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            var url = dir
            try? url.setResourceValues(values)
        }
        return dir
    }

    private static var listFile: URL { appSupportFile("downloads.json") }

    override init() {
        super.init()
        items = (try? JSONDecoder().decode([DownloadItem].self, from: Data(contentsOf: Self.listFile))) ?? []
        // Downloads that were running when the app was closed: find their
        // tasks again; ones without a task have to be retried.
        session.getAllTasks { tasks in
            let running = Set(tasks.compactMap(\.taskDescription))
            DispatchQueue.main.async {
                for i in self.items.indices where self.items[i].state == .queued || self.items[i].state == .downloading {
                    if !running.contains(self.items[i].id) {
                        let canResume = FileManager.default.fileExists(atPath: self.resumeFile(self.items[i].id).path)
                        self.items[i].state = canResume ? .paused : .failed
                        self.items[i].error = canResume ? "" : "Stopped. Tap Retry to start again."
                    }
                }
                self.save()
            }
        }
    }

    func item(_ id: String) -> DownloadItem? { items.first { $0.id == id } }

    /// Where a finished download is on the iPhone.
    func localURL(_ id: String) -> URL? {
        guard let item = item(id), item.state == .done else { return nil }
        let url = Self.folder.appendingPathComponent(item.fileName)
        return FileManager.default.fileExists(atPath: url.path) ? url : nil
    }

    func start(_ new: DownloadItem) {
        guard let url = URL(string: new.remoteURL) else { return }
        var item = new
        item.state = .queued
        item.received = 0
        item.error = ""
        items.removeAll { $0.id == item.id }
        items.append(item)
        save()
        let task = session.downloadTask(with: url)
        task.taskDescription = item.id
        task.resume()
    }

    func retry(_ id: String) {
        autoTries[id] = nil
        pausedByUser.remove(id)
        if canResume(id) { resumeTask(id) } else if let item = item(id) { start(item) }
    }

    /// Something started playing online: providers allow one connection,
    /// so running downloads pause until it stops.
    func holdForPlayback() {
        for item in items where item.state == .downloading || item.state == .queued {
            heldForPlayback.insert(item.id)
            pauseTask(item.id)
            update(item.id, { $0.error = "Paused while you watch (your provider allows one connection)." }, save: false)
        }
    }

    /// Playback stopped: continue the downloads it paused.
    func releaseAfterPlayback() {
        let held = heldForPlayback
        heldForPlayback = []
        for id in held where item(id)?.state == .paused && !pausedByUser.contains(id) {
            resumeTask(id)
        }
    }

    /// After a server error or a dropped connection: try again by itself a
    /// few times, waiting longer each time (509 = the provider's limit).
    private func scheduleRetry(_ id: String, reason: String) {
        guard !pausedByUser.contains(id), !heldForPlayback.contains(id) else { return }
        let tries = autoTries[id, default: 0]
        guard tries < maxAutoTries else {
            update(id, { $0.error = "\(reason) Gave up after \(tries) tries." }, save: true)
            return
        }
        autoTries[id] = tries + 1
        let wait = 30 * (1 << tries)
        update(id, { $0.error = "\(reason) Trying again in \(wait < 60 ? "\(wait) s" : "\(wait / 60) min")…" }, save: true)
        DispatchQueue.main.asyncAfter(deadline: .now() + .seconds(wait)) {
            guard let item = self.item(id), item.state == .paused || item.state == .failed,
                  !self.pausedByUser.contains(id), !self.heldForPlayback.contains(id) else { return }
            if self.canResume(id) { self.resumeTask(id) } else { self.start(item) }
        }
    }

    /// Where the "continue from here" data of a stopped download is kept.
    private func resumeFile(_ id: String) -> URL {
        Self.folder.appendingPathComponent(id.replacingOccurrences(of: ":", with: "-") + ".resume")
    }

    func canResume(_ id: String) -> Bool {
        FileManager.default.fileExists(atPath: resumeFile(id).path)
    }

    /// Pauses a running download, keeping what has been downloaded.
    func pause(_ id: String) {
        pausedByUser.insert(id)
        pauseTask(id)
    }

    private func pauseTask(_ id: String) {
        session.getAllTasks { tasks in
            for case let task as URLSessionDownloadTask in tasks where task.taskDescription == id {
                task.cancel { data in
                    if let data { try? data.write(to: self.resumeFile(id)) }
                }
            }
        }
        update(id, {
            $0.state = .paused
            $0.error = ""
        }, save: true)
    }

    /// Continues a paused or dropped download from where it stopped (or
    /// starts it again if the server doesn't allow that).
    func resume(_ id: String) {
        pausedByUser.remove(id)
        heldForPlayback.remove(id)
        autoTries[id] = nil
        resumeTask(id)
    }

    private func resumeTask(_ id: String) {
        guard let item = item(id) else { return }
        let file = resumeFile(id)
        guard let data = try? Data(contentsOf: file) else {
            start(item)
            return
        }
        try? FileManager.default.removeItem(at: file)
        let task = session.downloadTask(withResumeData: data)
        task.taskDescription = id
        task.resume()
        update(id, {
            $0.state = .downloading
            $0.error = ""
        }, save: true)
    }

    /// Stops a running download and forgets it.
    func cancel(_ id: String) {
        session.getAllTasks { tasks in
            tasks.filter { $0.taskDescription == id }.forEach { $0.cancel() }
        }
        try? FileManager.default.removeItem(at: resumeFile(id))
        items.removeAll { $0.id == id }
        save()
    }

    func delete(_ id: String) {
        guard let item = item(id) else { return }
        if item.state != .done {
            cancel(id)
            return
        }
        try? FileManager.default.removeItem(at: Self.folder.appendingPathComponent(item.fileName))
        items.removeAll { $0.id == id }
        save()
    }

    func deleteAll() {
        session.getAllTasks { tasks in tasks.forEach { $0.cancel() } }
        for item in items {
            try? FileManager.default.removeItem(at: Self.folder.appendingPathComponent(item.fileName))
            try? FileManager.default.removeItem(at: resumeFile(item.id))
        }
        items = []
        save()
    }

    /// Bytes used by finished downloads.
    var usedBytes: Int64 { items.filter { $0.state == .done }.reduce(0) { $0 + $1.total } }

    /// Free space on the iPhone.
    var freeBytes: Int64 {
        let values = try? Self.folder.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey])
        return values?.volumeAvailableCapacityForImportantUsage ?? 0
    }

    /// Screenshots: a few made-up downloads.
    func setDemo(_ demo: [DownloadItem]) {
        items = demo
    }

    private func save() {
        try? JSONEncoder().encode(items).write(to: Self.listFile, options: .atomic)
    }

    private func update(_ id: String, _ change: @escaping (inout DownloadItem) -> Void, save persist: Bool) {
        DispatchQueue.main.async {
            guard let i = self.items.firstIndex(where: { $0.id == id }) else { return }
            change(&self.items[i])
            if persist { self.save() }
        }
    }

    // MARK: URLSessionDownloadDelegate (called on a background queue)

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData bytesWritten: Int64,
                    totalBytesWritten: Int64, totalBytesExpectedToWrite: Int64) {
        guard let id = downloadTask.taskDescription else { return }
        let total = max(totalBytesExpectedToWrite, 0)
        let fraction = total > 0 ? Double(totalBytesWritten) / Double(total) : 0
        // Publish about every half percent, not for every packet.
        let last = DispatchQueue.main.sync { lastPublished[id] ?? -1 }
        guard fraction - last >= 0.005 || last < 0 else { return }
        DispatchQueue.main.async { self.lastPublished[id] = fraction }
        update(id, {
            $0.state = .downloading
            $0.received = totalBytesWritten
            $0.total = total
        }, save: last < 0)
    }

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        guard let id = downloadTask.taskDescription else { return }
        let status = (downloadTask.response as? HTTPURLResponse)?.statusCode ?? 200
        let size = (try? FileManager.default.attributesOfItem(atPath: location.path)[.size] as? Int64) ?? 0
        // Providers answer refused requests with a small error page.
        guard status == 200, size > 1_000_000 else {
            let reason = status == 509 ? "The provider's limit was reached (509)."
                : status != 200 ? "The server answered \(status)." : "The server sent no video."
            update(id, {
                $0.state = .failed
                $0.error = reason
            }, save: true)
            if status == 509 || status == 429 || status >= 500 {
                DispatchQueue.main.async { self.scheduleRetry(id, reason: reason) }
            }
            return
        }
        // The file must be moved before this method returns.
        let name = DispatchQueue.main.sync { items.first { $0.id == id }?.fileName } ?? "\(id.replacingOccurrences(of: ":", with: "-")).mp4"
        let dest = Self.folder.appendingPathComponent(name)
        try? FileManager.default.removeItem(at: dest)
        try? FileManager.default.removeItem(at: resumeFile(id))
        do {
            try FileManager.default.moveItem(at: location, to: dest)
            update(id, {
                $0.state = .done
                $0.received = size
                $0.total = size
                $0.error = ""
            }, save: true)
            DispatchQueue.main.async {
                self.autoTries[id] = nil
                self.pausedByUser.remove(id)
            }
        } catch {
            update(id, {
                $0.state = .failed
                $0.error = "Could not save: \(error.localizedDescription)"
            }, save: true)
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let id = task.taskDescription, let error else { return }
        let ns = error as NSError
        // Paused or cancelled by us: already handled.
        if ns.code == NSURLErrorCancelled && ns.userInfo[NSURLSessionDownloadTaskResumeData] == nil { return }
        if let data = ns.userInfo[NSURLSessionDownloadTaskResumeData] as? Data {
            try? data.write(to: resumeFile(id))
            if ns.code == NSURLErrorCancelled { return }
            // Dropped (network, the provider's limit, app closed): continue
            // from here, by itself after a while or with Resume.
            update(id, {
                if $0.state != .done {
                    $0.state = .paused
                    $0.error = "Stopped: \(error.localizedDescription)"
                }
            }, save: true)
            DispatchQueue.main.async { self.scheduleRetry(id, reason: "Stopped: \(error.localizedDescription)") }
            return
        }
        update(id, {
            if $0.state != .done {
                $0.state = .failed
                $0.error = error.localizedDescription
            }
        }, save: true)
        DispatchQueue.main.async { self.scheduleRetry(id, reason: error.localizedDescription) }
    }

    func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
        DispatchQueue.main.async {
            self.backgroundCompletion?()
            self.backgroundCompletion = nil
        }
    }
}

/// "1.4 GB", "820 MB".
func formatBytes(_ bytes: Int64) -> String {
    ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
}
