import AVFoundation
import Libmpv
import SwiftUI
import UIKit

// Video player: libmpv (MPVKit) drawing into a Metal layer. One player for
// the whole app; its view moves to wherever the video is shown. Port of
// the parts of the Windows app's player.rs that make sense on iPad.

/// Where playback is. Live: what the timeshift buffer holds, in stream
/// timestamps. Movies and episodes: 0 to the duration.
struct Timeline: Equatable {
    var pos: Double
    /// Oldest buffered moment (0 for movies).
    var start: Double
    /// Newest buffered moment (live), or the duration.
    var end: Double
    var paused: Bool
}

/// How to play a stream.
struct PlayOpts {
    var volume: Double
    var muted: Bool
    /// Live: seconds kept for rewinding (0 = off).
    var timeshiftSecs: Double
    /// A movie, episode or recording: it has a length and ends.
    var vod: Bool
    /// Start this many seconds in (resuming).
    var startSecs: Double
}

/// How a stream ended by itself.
enum PlayerExit {
    /// Played to the end.
    case ended
    /// Couldn't be opened at all.
    case failed(String)
    /// Dropped while playing.
    case dropped
}

/// A Metal layer that ignores the 1x1 size MoltenVK sometimes asks for.
final class MetalLayer: CAMetalLayer {
    override var drawableSize: CGSize {
        get { super.drawableSize }
        set {
            if newValue.width > 1 && newValue.height > 1 {
                super.drawableSize = newValue
            }
        }
    }
}

/// The view mpv draws into, its own layer being the Metal layer.
///
/// mpv on iPad doesn't notice when its layer changes size (it keeps
/// drawing at the first size: a small picture in a corner, or shifted).
/// So the view never changes size: it is a square as big as the screen's
/// longer side, mpv draws the picture in it with black bars, and each place
/// showing the video scales the whole view to fit (see `SurfaceHost`).
final class MPVView: UIView {
    override class var layerClass: AnyClass { MetalLayer.self }
    var metalLayer: MetalLayer { layer as! MetalLayer }

    /// Side of the square, in points.
    static let side: CGFloat = max(UIScreen.main.bounds.width, UIScreen.main.bounds.height)

    init() {
        super.init(frame: CGRect(x: 0, y: 0, width: Self.side, height: Self.side))
        backgroundColor = .black
        let scale = UIScreen.main.nativeScale
        metalLayer.contentsScale = scale
        metalLayer.framebufferOnly = true
        metalLayer.backgroundColor = UIColor.black.cgColor
        metalLayer.drawableSize = CGSize(width: Self.side * scale, height: Self.side * scale)
        isUserInteractionEnabled = false
    }

    required init?(coder: NSCoder) { fatalError("not used") }
}

@MainActor
final class MPVPlayer: ObservableObject {
    @Published private(set) var timeline: Timeline?
    /// A stream is loaded (playing, paused or still opening).
    @Published private(set) var isPlaying = false
    @Published private(set) var isVod = false
    /// Waiting for the network.
    @Published private(set) var buffering = false
    var onExit: ((PlayerExit) -> Void)?

    let view = MPVView()
    private var mpv: OpaquePointer?
    private var timeshiftSecs = 0.0
    /// First timestamp of the current live stream (start of the buffer).
    private var firstPos: Double?
    private var pos: Double?
    private var duration: Double?
    private var cacheEnd: Double?
    private var paused = false
    private var opened = false

    init() {
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
        try? AVAudioSession.sharedInstance().setActive(true)
        setUp()
    }

    private func setUp() {
        guard let mpv = mpv_create() else { return }
        self.mpv = mpv
        var layer = view.metalLayer
        mpv_set_option(mpv, "wid", MPV_FORMAT_INT64, &layer)
        mpv_set_option_string(mpv, "vo", "gpu-next")
        mpv_set_option_string(mpv, "gpu-api", "vulkan")
        mpv_set_option_string(mpv, "gpu-context", "moltenvk")
        mpv_set_option_string(mpv, "hwdec", "videotoolbox")
        mpv_set_option_string(mpv, "keep-open", "no")
        mpv_set_option_string(mpv, "idle", "yes")
        mpv_set_option_string(mpv, "cache", "yes")
        mpv_set_option_string(mpv, "demuxer-seekable-cache", "yes")
        mpv_set_option_string(mpv, "network-timeout", "20")
        mpv_set_option_string(mpv, "user-agent", "UNITV/0.2")
        mpv_set_option_string(mpv, "subs-match-os-language", "yes")
        mpv_set_option_string(mpv, "subs-fallback", "yes")
        mpv_request_log_messages(mpv, "no")
        guard mpv_initialize(mpv) >= 0 else { return }
        for (name, format) in [("time-pos", MPV_FORMAT_DOUBLE), ("duration", MPV_FORMAT_DOUBLE),
                               ("demuxer-cache-time", MPV_FORMAT_DOUBLE), ("pause", MPV_FORMAT_FLAG),
                               ("paused-for-cache", MPV_FORMAT_FLAG)] {
            mpv_observe_property(mpv, 0, name, format)
        }
        let me = Unmanaged.passUnretained(self).toOpaque()
        mpv_set_wakeup_callback(mpv, { ctx in
            guard let ctx else { return }
            let player = Unmanaged<MPVPlayer>.fromOpaque(ctx).takeUnretainedValue()
            DispatchQueue.main.async { player.readEvents() }
        }, me)
    }

    /// Timeshift window of the current stream in seconds (0 when off).
    var timeshiftWindow: Double { timeshiftSecs }

    func play(_ url: String, title: String, opts: PlayOpts) {
        guard let mpv else {
            onExit?(.failed("The video player could not start."))
            return
        }
        firstPos = nil
        pos = nil
        duration = nil
        cacheEnd = nil
        paused = false
        opened = false
        timeline = nil
        isVod = opts.vod
        timeshiftSecs = opts.vod ? 0 : opts.timeshiftSecs
        setString("volume", String(Int(opts.volume.rounded())))
        setString("mute", opts.muted ? "yes" : "no")
        setString("force-media-title", title)
        // Live: keep the last minutes in memory so they can be rewound.
        let backBytes = opts.vod ? 50 * 1024 * 1024 : Int(max(opts.timeshiftSecs, 60) * 1_000_000)
        setString("demuxer-max-back-bytes", String(backBytes))
        setString("demuxer-max-bytes", String(150 * 1024 * 1024))
        setString("pause", "no")
        setString("start", opts.vod && opts.startSecs > 1 ? "+\(Int(opts.startSecs))" : "none")
        command("loadfile", [url, "replace"])
        isPlaying = true
    }

    func stop() {
        command("stop", [])
        isPlaying = false
        timeline = nil
        buffering = false
    }

    func setPaused(_ on: Bool) {
        setString("pause", on ? "yes" : "no")
        paused = on
        publish()
    }

    func setVolume(_ volume: Double) { setString("volume", String(Int(volume.rounded()))) }
    func setMuted(_ muted: Bool) { setString("mute", muted ? "yes" : "no") }

    /// Jump to an absolute stream timestamp (inside the timeshift buffer, or
    /// seconds into a movie).
    func seek(to t: Double) {
        command("seek", [String(format: "%.3f", t), "absolute"])
        pos = t
        publish()
    }

    private func setString(_ name: String, _ value: String) {
        guard let mpv else { return }
        mpv_set_property_string(mpv, name, value)
    }

    private func command(_ name: String, _ args: [String]) {
        guard let mpv else { return }
        let all = [name] + args
        var cargs = all.map { UnsafePointer<CChar>(strdup($0)) }
        cargs.append(nil)
        defer { for p in cargs { free(UnsafeMutablePointer(mutating: p)) } }
        cargs.withUnsafeMutableBufferPointer { buf in
            _ = mpv_command(mpv, buf.baseAddress)
        }
    }

    private func readEvents() {
        guard let mpv else { return }
        while true {
            guard let event = mpv_wait_event(mpv, 0) else { break }
            let id = event.pointee.event_id
            if id == MPV_EVENT_NONE { break }
            switch id {
            case MPV_EVENT_PROPERTY_CHANGE:
                guard let data = event.pointee.data else { break }
                let prop = data.assumingMemoryBound(to: mpv_event_property.self).pointee
                let name = String(cString: prop.name)
                if prop.format == MPV_FORMAT_DOUBLE, let p = prop.data {
                    let v = p.assumingMemoryBound(to: Double.self).pointee
                    switch name {
                    case "time-pos":
                        pos = v
                        if firstPos == nil { firstPos = v }
                    case "duration": duration = v
                    case "demuxer-cache-time": cacheEnd = v
                    default: break
                    }
                } else if prop.format == MPV_FORMAT_FLAG, let p = prop.data {
                    let v = p.assumingMemoryBound(to: Int32.self).pointee != 0
                    if name == "pause" { paused = v }
                    if name == "paused-for-cache" { buffering = v }
                } else if name == "time-pos" {
                    pos = nil
                }
                publish()
            case MPV_EVENT_FILE_LOADED:
                opened = true
            case MPV_EVENT_END_FILE:
                guard let data = event.pointee.data else { break }
                let end = data.assumingMemoryBound(to: mpv_event_end_file.self).pointee
                // Replaced by the next file, or stopped by us: not an exit.
                if end.reason == MPV_END_FILE_REASON_STOP || end.reason == MPV_END_FILE_REASON_REDIRECT { break }
                guard isPlaying else { break }
                isPlaying = false
                timeline = nil
                let exit: PlayerExit
                if end.reason == MPV_END_FILE_REASON_EOF {
                    exit = isVod ? .ended : .dropped
                } else if !opened {
                    exit = .failed("Could not play this stream (offline, wrong ID, or try switching TS/M3U8 in Settings).")
                } else {
                    exit = .dropped
                }
                onExit?(exit)
            default:
                break
            }
        }
    }

    private func publish() {
        guard isPlaying, let pos else {
            if timeline != nil { timeline = nil }
            return
        }
        let new: Timeline?
        if isVod {
            new = duration.map { Timeline(pos: min(max(pos, 0), $0), start: 0, end: $0, paused: paused) }
        } else if timeshiftSecs > 0 {
            let end = max(cacheEnd ?? pos, pos)
            let start = max(min(firstPos ?? pos, pos), end - timeshiftSecs)
            new = Timeline(pos: pos, start: start, end: end, paused: paused)
        } else {
            new = nil
        }
        if new != timeline { timeline = new }
    }
}

/// Shows the app's one video view here. Only one surface should be on
/// screen at a time; the last one shown takes the video.
struct PlayerSurface: UIViewRepresentable {
    @EnvironmentObject var model: AppModel
    /// The full-screen surface takes the video while full screen is on;
    /// the others only while it is off (both exist during the switch).
    var fullscreen = false

    func makeUIView(context: Context) -> SurfaceHost {
        let host = SurfaceHost()
        host.backgroundColor = .black
        host.clipsToBounds = true
        return host
    }

    func updateUIView(_ host: SurfaceHost, context: Context) {
        guard fullscreen == model.fullscreen else { return }
        let video = model.player.view
        if video.superview !== host {
            video.removeFromSuperview()
            host.addSubview(video)
            host.setNeedsLayout()
        }
    }
}

/// Shows the fixed-size video view scaled to fit: a 16:9 picture fills
/// the box as far as it can without being cut or stretched (wider boxes
/// get bars at the sides, taller ones above and below).
final class SurfaceHost: UIView {
    override func layoutSubviews() {
        super.layoutSubviews()
        let side = MPVView.side
        let scale = min(bounds.width / side, bounds.height / (side * 9 / 16))
        for sub in subviews {
            sub.bounds = CGRect(x: 0, y: 0, width: side, height: side)
            sub.center = CGPoint(x: bounds.midX, y: bounds.midY)
            sub.transform = CGAffineTransform(scaleX: scale, y: scale)
        }
    }
}
