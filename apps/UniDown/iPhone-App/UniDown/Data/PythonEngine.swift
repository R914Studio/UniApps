import Foundation
import JavaScriptCore

/// Starts the embedded Python interpreter once per process.
final class PythonRuntime {
    static let shared = PythonRuntime()

    private let lock = NSLock()
    private var started = false
    private var startError: String?

    /// Starts Python (blocking; call off the main thread). Throws if it can't.
    func start() throws {
        lock.lock()
        defer { lock.unlock() }
        if started {
            if let startError { throw EngineError(startError) }
            return
        }
        started = true
        unidown_set_js_evaluator(evaluateJavaScript)
        var error: UnsafeMutablePointer<CChar>?
        let status = unidown_python_init(Bundle.main.bundlePath, &error)
        if status != 0 {
            let message = error.map { String(cString: $0) } ?? "Python failed to start"
            free(error)
            startError = message
            throw EngineError(message)
        }
    }

    /// Calls `unidown_bridge.<function>(argument)` and returns the raw JSON string.
    func call(_ function: String, _ argument: String) -> String {
        let raw = unidown_python_call(function, argument)
        defer { free(raw) }
        return String(cString: raw)
    }
}

/// Runs a JavaScript program in JavaScriptCore and returns its console.log output.
/// Used by yt-dlp to solve YouTube's player challenges (instead of Node/Deno).
private let evaluateJavaScript: unidown_js_evaluator = { codePointer in
    let code = String(cString: codePointer)
    var output = ""
    var failure: String?
    autoreleasepool {
        guard let context = JSContext() else {
            failure = "JavaScriptCore unavailable"
            return
        }
        context.exceptionHandler = { _, exception in
            failure = exception?.toString() ?? "JavaScript exception"
        }
        let log: @convention(block) () -> Void = {
            let parts = (JSContext.currentArguments() as? [JSValue] ?? []).map { $0.toString() ?? "" }
            output += parts.joined(separator: " ") + "\n"
        }
        let console = JSValue(newObjectIn: context)
        let logObject = unsafeBitCast(log, to: AnyObject.self)
        console?.setObject(logObject, forKeyedSubscript: "log" as NSString)
        console?.setObject(logObject, forKeyedSubscript: "info" as NSString)
        let silent: @convention(block) () -> Void = {}
        let silentObject = unsafeBitCast(silent, to: AnyObject.self)
        for name in ["warn", "error", "debug"] {
            console?.setObject(silentObject, forKeyedSubscript: name as NSString)
        }
        context.setObject(console, forKeyedSubscript: "console" as NSString)
        context.evaluateScript(code)
    }
    if let failure, output.isEmpty {
        // Same shape the yt-dlp solver prints on errors, so it reports it cleanly.
        let payload = try? JSONSerialization.data(withJSONObject: ["type": "error", "error": failure])
        output = payload.flatMap { String(data: $0, encoding: .utf8) } ?? #"{"type":"error","error":"JavaScript exception"}"#
    }
    return strdup(output)
}

/// The real engine: UniDown's Python extractors running inside the app.
final class PythonEngine: MediaEngine {
    static let shared = PythonEngine()

    private let startup: Task<Void, Error>

    init() {
        startup = Task.detached(priority: .userInitiated) {
            try PythonRuntime.shared.start()
        }
    }

    private struct Envelope<T: Decodable>: Decodable {
        let ok: Bool
        let error: String?
        let data: T?
    }

    private func call<T: Decodable>(_ function: String, _ argument: String, as type: T.Type) async throws -> T {
        try await startup.value
        let raw = await Task.detached(priority: .userInitiated) {
            PythonRuntime.shared.call(function, argument)
        }.value
        guard let data = raw.data(using: .utf8) else { throw EngineError("Something went wrong while reading that link.") }
        let envelope: Envelope<T>
        do {
            envelope = try JSONDecoder().decode(Envelope<T>.self, from: data)
        } catch {
            throw EngineError("Something went wrong while reading that link.")
        }
        guard envelope.ok, let value = envelope.data else {
            throw EngineError(envelope.error ?? "Something went wrong while reading that link.")
        }
        return value
    }

    func analyze(_ url: String) async throws -> AnalyzeResult {
        let arg = try String(data: JSONSerialization.data(withJSONObject: ["url": url]), encoding: .utf8)!
        return try await call("analyze", arg, as: AnalyzeResult.self)
    }

    /// At most three header reads at once, off Swift's shared thread pool
    /// (each one blocks on the network inside Python).
    private static let probeQueue: OperationQueue = {
        let q = OperationQueue()
        q.maxConcurrentOperationCount = 3
        q.qualityOfService = .utility
        return q
    }()

    func imageSize(token: String, index: Int) async -> PixelSize? {
        guard (try? await startup.value) != nil,
              let data = try? JSONSerialization.data(withJSONObject: ["token": token, "index": index]),
              let arg = String(data: data, encoding: .utf8) else { return nil }
        let raw: String = await withCheckedContinuation { cont in
            Self.probeQueue.addOperation { cont.resume(returning: PythonRuntime.shared.call("image_size", arg)) }
        }
        guard let json = raw.data(using: .utf8),
              let env = try? JSONDecoder().decode(Envelope<PixelSize>.self, from: json),
              let size = env.data, size.width > 0, size.height > 0 else { return nil }
        return size
    }

    /// Raw JSON from a diagnostics function (selftest / logs).
    func diagnostics(_ function: String) async throws -> String {
        try await startup.value
        return await Task.detached { PythonRuntime.shared.call(function, "") }.value
    }

    private struct JobStart: Decodable { let job: String }

    private struct JobFile: Decodable {
        let path: String
        let role: String
        let kind: String
    }

    private struct JobStatus: Decodable {
        let state: String
        let got: Int64
        let total: Int64
        let part: Int
        let parts: Int
        let files: [JobFile]
        let name: String
        let error: String
    }

    func download(token: String, item: MediaItem, quality: Int,
                  progress: @escaping @Sendable (DownloadProgress) -> Void) async throws -> DownloadedFile {
        let workdir = FileManager.default.temporaryDirectory
            .appendingPathComponent("unidown_\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: workdir, withIntermediateDirectories: true)
        let arg = try String(data: JSONSerialization.data(withJSONObject: [
            "token": token, "index": item.index, "q": quality, "dir": workdir.path,
        ]), encoding: .utf8)!
        let job = try await call("start_download", arg, as: JobStart.self).job

        var status: JobStatus
        while true {
            status = try await call("job_status", job, as: JobStatus.self)
            if status.state != "running" { break }
            progress(DownloadProgress(got: status.got, total: status.total, part: status.part, parts: status.parts))
            try await Task.sleep(nanoseconds: 250_000_000)
        }
        guard status.state == "done", !status.files.isEmpty else {
            throw EngineError(status.error.isEmpty ? "Download failed" : status.error)
        }

        let final = workdir.appendingPathComponent(status.name.isEmpty ? "UniDown_media" : status.name)
        let files = status.files.map { URL(fileURLWithPath: $0.path) }
        if status.files.count > 1,
           let video = status.files.first(where: { $0.role == "video" }),
           let audio = status.files.first(where: { $0.role == "audio" }) {
            // yt-dlp fetched separate streams: merge them like ffmpeg did on the PC.
            let merged = workdir.appendingPathComponent("merged.mp4")
            do {
                try await MediaMerger.merge(video: URL(fileURLWithPath: video.path),
                                            audio: URL(fileURLWithPath: audio.path), to: merged)
            } catch {
                throw EngineError("Couldn't combine the video and audio on this iPhone. Try another quality.")
            }
            let compatible = await MediaMerger.makePhotosCompatible(merged)
            try? FileManager.default.moveItem(at: compatible, to: final)
            files.forEach { try? FileManager.default.removeItem(at: $0) }
            return DownloadedFile(url: final, kind: .video)
        }

        let single = status.files[0]
        var url = URL(fileURLWithPath: single.path)
        let kind: SavedKind = item.isVideo || single.kind == "video" ? .video : .image
        if kind == .video { url = await MediaMerger.makePhotosCompatible(url) }
        let finalURL = kind == .video && url.pathExtension.lowercased() == "mp4"
            ? final.deletingPathExtension().appendingPathExtension("mp4") : final
        do {
            try FileManager.default.moveItem(at: url, to: finalURL)
            return DownloadedFile(url: finalURL, kind: kind)
        } catch {
            return DownloadedFile(url: url, kind: kind)
        }
    }
}
