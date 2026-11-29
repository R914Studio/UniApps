import Accelerate
import AVFoundation
import AVKit
import CoreMedia
import Libmpv
import SwiftUI
import UIKit

// Video player: libmpv (MPVKit) drawing into a Metal layer. One player for
// the whole app; its view moves to wherever the video is shown. Port of
// the parts of the Windows app's player.rs that make sense on iPhone.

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

/// The view the video is shown in: Apple's sample buffer layer, fed with
/// the frames mpv draws (see `FrameRenderer`). Being Apple's layer, it
/// scales with its view and can go into picture-in-picture.
final class MPVView: UIView {
    override class var layerClass: AnyClass { AVSampleBufferDisplayLayer.self }
    var displayLayer: AVSampleBufferDisplayLayer { layer as! AVSampleBufferDisplayLayer }

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .black
        displayLayer.videoGravity = .resizeAspect
        isUserInteractionEnabled = false
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// Called with the view's width in pixels whenever it changes.
    var onResize: ((Int) -> Void)?
    /// Called when the view is put in a window (or taken out).
    var onWindow: (() -> Void)?

    override func didMoveToWindow() {
        super.didMoveToWindow()
        onWindow?()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        onResize?(Int(bounds.width * contentScaleFactor))
    }
}

/// Draws mpv's frames on the CPU (mpv's software renderer, so it also
/// works in the background for picture-in-picture) into pixel buffers and
/// hands them to the display layer. With AI upscaling on (and the app in
/// front), a picture smaller than the view is drawn at its own size and
/// enlarged by MetalFX on the graphics chip (see Upscaler).
final class FrameRenderer {
    private let queue = DispatchQueue(label: "unitv.render", qos: .userInteractive)
    private var ctx: OpaquePointer?
    private let layer: AVSampleBufferDisplayLayer
    private var pool: CVPixelBufferPool?
    private var poolSize = (0, 0)
    private var format: CMVideoFormatDescription?
    private let lock = NSLock()
    private var videoSize = (0, 0)
    /// The view's width in pixels (0 = not known yet).
    private var viewWidth = 0
    /// Frames wider than this are drawn smaller (the layer scales them).
    private let maxWidth = 1920
    /// Never draw narrower than this, so picture-in-picture (which can be
    /// made bigger than the view) stays sharp.
    private let minWidth = 960
    /// Upscaled pictures are at most this wide, and at most twice the original.
    private let maxUpscaledWidth = 3840
    /// AI upscaling is turned on (Picture settings).
    private var upscaleOn = false
    /// The app is in front (the graphics chip can't be used in the background).
    private var foreground = true
    private var upscaler: Upscaler?
    private var upscalerTried = false
    private var upscaling = false
    /// Called (on the main thread) when upscaling starts or stops.
    var onUpscaling: ((Bool) -> Void)?
    /// Called (on the main thread) with the first frame of each stream.
    var onFirstFrame: (() -> Void)?
    private var sentFirstFrame = false

    init?(mpv: OpaquePointer, layer: AVSampleBufferDisplayLayer) {
        self.layer = layer
        let api = strdup("sw")
        defer { free(api) }
        var params = [mpv_render_param(type: MPV_RENDER_PARAM_API_TYPE, data: UnsafeMutableRawPointer(api)), mpv_render_param()]
        guard mpv_render_context_create(&ctx, mpv, &params) >= 0, let ctx else { return nil }
        mpv_render_context_set_update_callback(ctx, { me in
            guard let me else { return }
            let r = Unmanaged<FrameRenderer>.fromOpaque(me).takeUnretainedValue()
            r.queue.async { r.render() }
        }, Unmanaged.passUnretained(self).toOpaque())
    }

    /// The video's display size, from mpv's dwidth / dheight.
    func setVideoSize(_ w: Int, _ h: Int) {
        lock.lock()
        videoSize = (w, h)
        lock.unlock()
    }

    /// Frames are drawn no wider than the view shows them: every pixel is
    /// converted on the CPU, so a small player costs much less.
    func setViewWidth(_ w: Int) {
        lock.lock()
        viewWidth = w
        lock.unlock()
    }

    func setUpscale(_ on: Bool) {
        lock.lock()
        upscaleOn = on
        lock.unlock()
    }

    func setForeground(_ on: Bool) {
        lock.lock()
        foreground = on
        lock.unlock()
    }

    /// A new stream is starting.
    func newStream() {
        lock.lock()
        sentFirstFrame = false
        lock.unlock()
    }

    func clear() {
        DispatchQueue.main.async { self.layer.flushAndRemoveImage() }
    }

    private func render() {
        guard let ctx else { return }
        let flags = mpv_render_context_update(ctx)
        guard flags & 1 != 0 else { return }
        lock.lock()
        var (w, h) = videoSize
        let shown = viewWidth
        let wantUpscale = upscaleOn && foreground
        let first = !sentFirstFrame
        sentFirstFrame = true
        lock.unlock()
        if first { DispatchQueue.main.async { self.onFirstFrame?() } }
        if w <= 0 || h <= 0 { (w, h) = (1280, 720) }
        let limit = shown > 0 ? min(maxWidth, max(minWidth, shown)) : maxWidth
        if w > limit {
            h = h * limit / w
            w = limit
        }
        w -= w % 2
        h -= h % 2
        // Upscale only what the view shows noticeably bigger than it is.
        var out: (Int, Int)?
        if wantUpscale && shown > w * 11 / 10 {
            if !upscalerTried {
                upscalerTried = true
                upscaler = Upscaler()
            }
            if upscaler != nil {
                let ow = min(shown, w * 2, maxUpscaledWidth) & ~1
                out = (ow, (h * ow / w) & ~1)
            }
        }
        guard let buffer = pixelBuffer(w, h) else { return }
        CVPixelBufferLockBaseAddress(buffer, [])
        guard let base = CVPixelBufferGetBaseAddress(buffer) else {
            CVPixelBufferUnlockBaseAddress(buffer, [])
            return
        }
        var stride = CVPixelBufferGetBytesPerRow(buffer)
        var size: [Int32] = [Int32(w), Int32(h)]
        let fmt = strdup("bgr0")
        size.withUnsafeMutableBufferPointer { sizePtr in
            withUnsafeMutablePointer(to: &stride) { stridePtr in
                var params = [
                    mpv_render_param(type: MPV_RENDER_PARAM_SW_SIZE, data: UnsafeMutableRawPointer(sizePtr.baseAddress!)),
                    mpv_render_param(type: MPV_RENDER_PARAM_SW_FORMAT, data: UnsafeMutableRawPointer(fmt)),
                    mpv_render_param(type: MPV_RENDER_PARAM_SW_STRIDE, data: UnsafeMutableRawPointer(stridePtr)),
                    mpv_render_param(type: MPV_RENDER_PARAM_SW_POINTER, data: base),
                    mpv_render_param(),
                ]
                _ = mpv_render_context_render(ctx, &params)
            }
        }
        free(fmt)
        // mpv leaves the fourth byte at 0; make the picture opaque.
        var image = vImage_Buffer(data: base, height: vImagePixelCount(h), width: vImagePixelCount(w), rowBytes: stride)
        vImageOverwriteChannelsWithScalar_ARGB8888(255, &image, &image, 0x1, vImage_Flags(kvImageNoFlags))
        CVPixelBufferUnlockBaseAddress(buffer, [])
        let big = out.flatMap { upscaler?.upscale(buffer, to: $0.0, $0.1) }
        if (big != nil) != upscaling {
            upscaling = big != nil
            let on = upscaling
            DispatchQueue.main.async { self.onUpscaling?(on) }
        }
        enqueue(big ?? buffer)
    }

    private func pixelBuffer(_ w: Int, _ h: Int) -> CVPixelBuffer? {
        if pool == nil || poolSize != (w, h) {
            pool = nil
            CVPixelBufferPoolCreate(nil, nil, pixelBufferAttributes(w, h), &pool)
            poolSize = (w, h)
            format = nil
        }
        guard let pool else { return nil }
        var buffer: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer)
        return buffer
    }

    private func enqueue(_ buffer: CVPixelBuffer) {
        if format == nil || !CMVideoFormatDescriptionMatchesImageBuffer(format!, imageBuffer: buffer) {
            CMVideoFormatDescriptionCreateForImageBuffer(allocator: nil, imageBuffer: buffer, formatDescriptionOut: &format)
        }
        guard let format else { return }
        var timing = CMSampleTimingInfo(duration: .invalid, presentationTimeStamp: CMClockGetTime(CMClockGetHostTimeClock()),
                                        decodeTimeStamp: .invalid)
        var sample: CMSampleBuffer?
        CMSampleBufferCreateReadyWithImageBuffer(allocator: nil, imageBuffer: buffer, formatDescription: format,
                                                 sampleTiming: &timing, sampleBufferOut: &sample)
        guard let sample else { return }
        if let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: true) as? [NSMutableDictionary],
           let first = attachments.first {
            first[kCMSampleAttachmentKey_DisplayImmediately] = true
        }
        if layer.status == .failed { layer.flush() }
        layer.enqueue(sample)
    }
}

/// Picture-in-picture: play / pause and skipping from the PiP window.
final class PiPDelegate: NSObject, AVPictureInPictureSampleBufferPlaybackDelegate, AVPictureInPictureControllerDelegate {
    weak var player: MPVPlayer?

    func pictureInPictureController(_ c: AVPictureInPictureController, setPlaying playing: Bool) {
        MainActor.assumeIsolated { player?.setPaused(!playing) }
    }

    func pictureInPictureControllerTimeRangeForPlayback(_ c: AVPictureInPictureController) -> CMTimeRange {
        CMTimeRange(start: .negativeInfinity, duration: .positiveInfinity)
    }

    func pictureInPictureControllerIsPlaybackPaused(_ c: AVPictureInPictureController) -> Bool {
        MainActor.assumeIsolated { player?.timeline?.paused ?? false }
    }

    func pictureInPictureController(_ c: AVPictureInPictureController, didTransitionToRenderSize newRenderSize: CMVideoDimensions) {}

    func pictureInPictureController(_ c: AVPictureInPictureController, skipByInterval skipInterval: CMTime,
                                    completion completionHandler: @escaping () -> Void) {
        MainActor.assumeIsolated { player?.skip(skipInterval.seconds) }
        completionHandler()
    }

    /// Set when the PiP window goes back into the app; not when it is closed.
    private var restored = false

    func pictureInPictureControllerWillStartPictureInPicture(_ c: AVPictureInPictureController) {
        restored = false
    }

    func pictureInPictureController(_ c: AVPictureInPictureController,
                                    restoreUserInterfaceForPictureInPictureStopWithCompletionHandler completionHandler: @escaping (Bool) -> Void) {
        restored = true
        completionHandler(true)
    }

    func pictureInPictureControllerDidStopPictureInPicture(_ c: AVPictureInPictureController) {
        // Closed with its ✕ (not taken back into the app): stop what plays.
        if !restored { MainActor.assumeIsolated { player?.onPiPClosed?() } }
        restored = false
    }
}

@MainActor
final class MPVPlayer: ObservableObject {
    @Published private(set) var timeline: Timeline?
    /// A stream is loaded (playing, paused or still opening).
    @Published private(set) var isPlaying = false
    @Published private(set) var isVod = false
    /// Waiting for the network.
    @Published private(set) var buffering = false
    /// The picture's own size ("1080p · 50 fps"), once known.
    @Published private(set) var videoInfo: String?
    /// The picture is being enlarged by AI upscaling right now.
    @Published private(set) var upscaling = false
    var onExit: ((PlayerExit) -> Void)?
    /// The picture-in-picture window was closed (not taken back into the app).
    var onPiPClosed: (() -> Void)?

    let view = MPVView(frame: CGRect(x: 0, y: 0, width: 16, height: 9))
    private var mpv: OpaquePointer?
    private var renderer: FrameRenderer?
    private var pip: AVPictureInPictureController?
    private let pipDelegate = PiPDelegate()
    private var videoWidth = 0
    private var videoHeight = 0
    private var timeshiftSecs = 0.0
    /// First timestamp of the current live stream (start of the buffer).
    private var firstPos: Double?
    private var pos: Double?
    private var duration: Double?
    private var cacheEnd: Double?
    private var paused = false
    private var opened = false
    private var picture = Picture()
    private var pictureApplied = false
    private var sourceWidth = 0
    private var sourceHeight = 0
    private var fps = 0.0

    init() {
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
        try? AVAudioSession.sharedInstance().setActive(true)
        setUp()
    }

    private func setUp() {
        guard let mpv = mpv_create() else { return }
        self.mpv = mpv
        // mpv decodes (with the hardware decoder) and draws frames for us;
        // they are shown by Apple's layer (see FrameRenderer).
        mpv_set_option_string(mpv, "vo", "libmpv")
        mpv_set_option_string(mpv, "hwdec", "videotoolbox-copy")
        // Faster colour conversion and scaling in the CPU renderer.
        mpv_set_option_string(mpv, "sw-fast", "yes")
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
        renderer = FrameRenderer(mpv: mpv, layer: view.displayLayer)
        view.onResize = { [weak renderer] w in renderer?.setViewWidth(w) }
        renderer?.onUpscaling = { [weak self] on in MainActor.assumeIsolated { self?.upscaling = on } }
        renderer?.onFirstFrame = { [weak self] in MainActor.assumeIsolated { self?.pipReady() } }
        view.onWindow = { [weak self] in MainActor.assumeIsolated { self?.pipReady() } }
        // The graphics chip is off-limits in the background: upscaling pauses there.
        let center = NotificationCenter.default
        center.addObserver(forName: UIApplication.willResignActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.renderer?.setForeground(false) }
        }
        center.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.renderer?.setForeground(true) }
        }
        for (name, format) in [("time-pos", MPV_FORMAT_DOUBLE), ("duration", MPV_FORMAT_DOUBLE),
                               ("demuxer-cache-time", MPV_FORMAT_DOUBLE), ("pause", MPV_FORMAT_FLAG),
                               ("paused-for-cache", MPV_FORMAT_FLAG), ("dwidth", MPV_FORMAT_INT64),
                               ("dheight", MPV_FORMAT_INT64), ("video-params/w", MPV_FORMAT_INT64),
                               ("video-params/h", MPV_FORMAT_INT64), ("container-fps", MPV_FORMAT_DOUBLE)] {
            mpv_observe_property(mpv, 0, name, format)
        }
        pipDelegate.player = self
        // The layer's clock runs while something plays: that's how iOS tells
        // video is playing, so that swiping home starts picture-in-picture.
        var timebase: CMTimebase?
        CMTimebaseCreateWithSourceClock(allocator: nil, sourceClock: CMClockGetHostTimeClock(), timebaseOut: &timebase)
        if let timebase {
            CMTimebaseSetTime(timebase, time: CMClockGetTime(CMClockGetHostTimeClock()))
            CMTimebaseSetRate(timebase, rate: 0)
            view.displayLayer.controlTimebase = timebase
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
        videoInfo = nil
        (sourceWidth, sourceHeight, fps) = (0, 0, 0)
        renderer?.newStream()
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
        pipReady()
    }

    var canPiP: Bool { AVPictureInPictureController.isPictureInPictureSupported() }

    func startPiP() {
        pipReady()
        pip?.startPictureInPicture()
    }

    /// Picture-in-picture, also by itself when leaving the app while playing.
    /// iOS only starts it by itself if, at the moment the app is left, the
    /// controller already sees the video on screen and playing. Made the
    /// first time the video view is in a window (made at launch, before the
    /// view was anywhere, the first swipe home did nothing), and told again
    /// whenever playback starts, pauses or the view moves.
    private func pipReady() {
        guard AVPictureInPictureController.isPictureInPictureSupported() else { return }
        if pip == nil, view.window != nil {
            let source = AVPictureInPictureController.ContentSource(sampleBufferDisplayLayer: view.displayLayer,
                                                                    playbackDelegate: pipDelegate)
            let controller = AVPictureInPictureController(contentSource: source)
            controller.delegate = pipDelegate
            controller.canStartPictureInPictureAutomaticallyFromInline = true
            pip = controller
        }
        syncClock()
        pip?.invalidatePlaybackState()
    }

    /// Runs the layer's clock while something plays; stops it when paused or stopped.
    private func syncClock() {
        guard let tb = view.displayLayer.controlTimebase else { return }
        let running = isPlaying && !paused
        if running && CMTimebaseGetRate(tb) == 0 {
            CMTimebaseSetTime(tb, time: CMClockGetTime(CMClockGetHostTimeClock()))
        }
        CMTimebaseSetRate(tb, rate: running ? 1 : 0)
    }

    /// Applies picture settings, at once if something is playing.
    func setPicture(_ p: Picture) {
        let old = picture
        picture = p
        renderer?.setUpscale(p.aiUpscale && Upscaler.supported)
        if !pictureApplied || p.hqScaling != old.hqScaling {
            setString("sw-fast", p.hqScaling ? "no" : "yes")
        }
        if pictureApplied && p.sameFilters(as: old) {
            // Only numbers changed: tell the running filters (no restart, no stutter).
            if p.hasColour && p.eqValues.map(\.1) != old.eqValues.map(\.1) {
                for (name, value) in p.eqValues { command("vf-command", ["ueq", name, value]) }
            }
            if p.hasSharpness && p.casStrength != old.casStrength {
                command("vf-command", ["ucas", "strength", p.casStrength])
            }
        } else {
            setString("vf", p.mpvFilters)
        }
        pictureApplied = true
    }

    /// Seconds forward (or back, negative) from where playback is.
    func skip(_ secs: Double) {
        guard let tl = timeline else { return }
        let last = isVod ? tl.end - 2 : tl.end - 1
        seek(to: min(max(tl.pos + secs, tl.start), max(last, tl.start)))
    }

    func stop() {
        command("stop", [])
        renderer?.clear()
        isPlaying = false
        timeline = nil
        buffering = false
        videoInfo = nil
        syncClock()
    }

    func setPaused(_ on: Bool) {
        setString("pause", on ? "yes" : "no")
        paused = on
        syncClock()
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
                    case "container-fps":
                        fps = v
                        updateVideoInfo()
                    default: break
                    }
                } else if prop.format == MPV_FORMAT_FLAG, let p = prop.data {
                    let v = p.assumingMemoryBound(to: Int32.self).pointee != 0
                    if name == "pause" {
                        paused = v
                        syncClock()
                        pip?.invalidatePlaybackState()
                    }
                    if name == "paused-for-cache" { buffering = v }
                } else if prop.format == MPV_FORMAT_INT64, let p = prop.data {
                    let v = Int(p.assumingMemoryBound(to: Int64.self).pointee)
                    switch name {
                    case "dwidth": videoWidth = v
                    case "dheight": videoHeight = v
                    case "video-params/w": sourceWidth = v
                    case "video-params/h": sourceHeight = v
                    default: break
                    }
                    renderer?.setVideoSize(videoWidth, videoHeight)
                    updateVideoInfo()
                } else if name == "time-pos" {
                    pos = nil
                }
                publish()
            case MPV_EVENT_FILE_LOADED:
                opened = true
                pipReady()
            case MPV_EVENT_END_FILE:
                guard let data = event.pointee.data else { break }
                let end = data.assumingMemoryBound(to: mpv_event_end_file.self).pointee
                // Replaced by the next file, or stopped by us: not an exit.
                if end.reason == MPV_END_FILE_REASON_STOP || end.reason == MPV_END_FILE_REASON_REDIRECT { break }
                guard isPlaying else { break }
                isPlaying = false
                timeline = nil
                videoInfo = nil
                syncClock()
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

    private func updateVideoInfo() {
        guard isPlaying, let res = resolutionLabel(width: sourceWidth, height: sourceHeight) else { return }
        let info = fps > 1 ? "\(res) · \(Int(fps.rounded())) fps" : res
        if info != videoInfo { videoInfo = info }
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

/// Keeps the video view exactly as big as itself (the layer keeps the
/// picture's shape inside).
final class SurfaceHost: UIView {
    override func layoutSubviews() {
        super.layoutSubviews()
        for sub in subviews where sub.frame != bounds {
            sub.frame = bounds
        }
    }
}
