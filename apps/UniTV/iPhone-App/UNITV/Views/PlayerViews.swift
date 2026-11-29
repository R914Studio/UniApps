import SwiftUI

// The player card (video, seek row, controls), the full player page, the
// small player for Continue watching, and full screen. Port of the Windows
// app's ui/player.rs.

/// Height of the rows under the video (phone: a seek row and one row of buttons).
let controlsHeight: CGFloat = 10 + 32 + 6 + 48 + 10

struct PlayerCard: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer
    var idle = "Pick a channel below"

    var body: some View {
        VStack(spacing: 0) {
            ZStack(alignment: .topLeading) {
                Color.black
                if player.isPlaying || model.reconnecting {
                    PlayerSurface()
                } else {
                    Text(idle).font(.system(size: 17)).foregroundStyle(Theme.muted)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                if model.reconnecting {
                    Text("Reconnecting…").font(.system(size: 17)).foregroundStyle(Theme.muted)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                VideoBadges().padding(10)
            }
            .clipShape(UnevenRoundedRectangle(topLeadingRadius: 13, topTrailingRadius: 13))
            .contentShape(Rectangle())
            .onTapGesture(count: 2) { model.fullscreen = true }
            .gesture(DragGesture(minimumDistance: 30).onEnded { g in
                let (dx, dy) = (g.translation.width, g.translation.height)
                if dy < -80 && abs(dx) < 80 {
                    model.fullscreen = true
                } else if abs(dx) > 100 && abs(dy) < 80 && !player.isVod && player.isPlaying {
                    model.switchChannel(dx < 0 ? 1 : -1)
                }
            })
            VStack(spacing: 6) {
                SeekRow()
                ControlRow()
            }
            .padding(.horizontal, 10)
            .padding(.top, 10)
            .padding(.bottom, 10)
        }
        .background(RoundedRectangle(cornerRadius: 14).fill(Theme.card))
        .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Theme.line))
    }
}

/// LIVE (or how far behind) / PAUSED, and the name, over the video.
struct VideoBadges: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer

    var body: some View {
        if player.isPlaying, let now = model.now {
            HStack(spacing: 8) {
                if let tl = player.timeline, tl.paused {
                    Badge(text: "PAUSED", fill: .black)
                } else if !player.isVod {
                    let behind = player.timeline.map { max($0.end - $0.pos, 0) } ?? 0
                    if behind < liveSlackSecs {
                        Badge(text: "● LIVE", fill: Theme.live)
                    } else {
                        Badge(text: "−\(formatDuration(behind))", fill: .black)
                    }
                }
                Badge(text: now.title, fill: .black, color: Theme.text).lineLimit(1)
                ResolutionBadge()
            }
        }
    }
}

/// Live: how far behind, the buffer track, GO LIVE. Movies: time played,
/// the track, time left.
struct SeekRow: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer
    @State private var dragging: Double?

    var body: some View {
        HStack(spacing: 10) {
            if let tl = player.timeline {
                if player.isVod {
                    Text(formatDuration(dragging ?? tl.pos)).monospacedDigit().frame(width: 58, alignment: .leading)
                    track(tl, range: 0...max(tl.end, 1), value: tl.pos)
                    Text("−\(formatDuration(tl.end - (dragging ?? tl.pos)))").monospacedDigit().frame(width: 64, alignment: .trailing)
                } else {
                    let behind = tl.end - (dragging ?? tl.pos)
                    Text(behind < liveSlackSecs ? "Live" : "−\(formatDuration(behind))").monospacedDigit()
                        .frame(width: 58, alignment: .leading)
                    track(tl, range: tl.start...max(tl.end, tl.start + 1), value: tl.pos)
                    AppButton(label: "GO LIVE", height: 32, enabled: tl.end - tl.pos >= liveSlackSecs || tl.paused) { model.goLive() }
                }
            } else {
                Text(player.isVod ? "0:00" : "Live").foregroundStyle(Theme.disabled).frame(width: 58, alignment: .leading)
                Capsule().fill(Theme.lineStrong).frame(height: 4)
                if !player.isVod { AppButton(label: "GO LIVE", height: 32, enabled: false) {} }
            }
        }
        .font(.system(size: 12))
        .foregroundStyle(Theme.muted)
        .frame(height: 32)
    }

    /// A thin track with a big touch area: drag or tap to seek.
    private func track(_ tl: Timeline, range: ClosedRange<Double>, value: Double) -> some View {
        GeometryReader { geo in
            let w = max(geo.size.width, 1)
            let v = dragging ?? value
            let frac = (v - range.lowerBound) / max(range.upperBound - range.lowerBound, 1)
            ZStack(alignment: .leading) {
                Capsule().fill(Theme.lineStrong).frame(height: 4)
                Capsule().fill(Theme.accent).frame(width: w * min(max(frac, 0), 1), height: 4)
                Circle().fill(.white).frame(width: dragging == nil ? 16 : 22)
                    .offset(x: w * min(max(frac, 0), 1) - (dragging == nil ? 8 : 11))
            }
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { g in
                    let f = min(max(g.location.x / w, 0), 1)
                    dragging = range.lowerBound + f * (range.upperBound - range.lowerBound)
                }
                .onEnded { _ in
                    if let t = dragging { model.seek(t) }
                    dragging = nil
                })
        }
    }
}

/// Rewind, play/pause, forward, previous/next; Picture, PiP, full screen.
/// Upright on the phone there is no room for Stop and the volume slider
/// (the phone's own buttons set the volume); full screen, sideways, has them.
struct ControlRow: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer
    /// The row in the full-screen controls.
    var fullscreen = false

    var body: some View {
        let tl = player.timeline
        let canSeek = tl != nil
        let size: CGFloat = fullscreen ? touchSize : 36
        let kind: AppButton.Kind = fullscreen ? .soft : .ghost
        HStack(spacing: fullscreen ? 8 : 2) {
            AppButton(kind: kind, icon: "gobackward.30", height: size, enabled: canSeek) { if let tl { model.seek(tl.pos - skipSecs) } }
                .accessibilityLabel("Rewind 30 seconds")
            Button(action: model.togglePause) {
                Image(systemName: tl?.paused ?? true ? "play.fill" : "pause.fill")
                    .font(.system(size: fullscreen ? 22 : 19, weight: .bold))
                    .foregroundStyle(canSeek ? Theme.bg : Theme.disabled)
                    .frame(width: fullscreen ? 56 : 48, height: fullscreen ? 56 : 48)
                    .background(Circle().fill(canSeek ? Theme.accent : Theme.raised))
            }
            .buttonStyle(PressStyle())
            .disabled(!canSeek)
            .accessibilityLabel(tl?.paused ?? true ? "Play" : "Pause")
            AppButton(kind: kind, icon: "goforward.30", height: size, enabled: canSeek) { if let tl { model.seek(tl.pos + skipSecs) } }
                .accessibilityLabel("Forward 30 seconds")
            if fullscreen {
                AppButton(kind: .soft, icon: "stop.fill", enabled: player.isPlaying || model.reconnecting) { model.stop() }
                    .accessibilityLabel("Stop")
            }
            StepButtons(compact: !fullscreen)
            Spacer(minLength: 0)
            if fullscreen { VolumeControls(sliderWidth: 140) }
            PictureButton(fullscreen: fullscreen, height: size)
            if player.canPiP {
                AppButton(kind: .ghost, icon: "pip.enter", height: size, enabled: player.isPlaying) { player.startPiP() }
                    .accessibilityLabel("Picture in picture")
            }
            AppButton(kind: .ghost, icon: model.fullscreen ? "arrow.down.right.and.arrow.up.left" : "arrow.up.left.and.arrow.down.right",
                      height: size, enabled: player.isPlaying || model.fullscreen) {
                model.fullscreen.toggle()
            }
            .accessibilityLabel(model.fullscreen ? "Exit full screen" : "Full screen")
        }
    }
}

/// Previous / next channel, movie or episode, depending on what plays.
struct StepButtons: View {
    @EnvironmentObject var model: AppModel
    /// Upright on the phone: borderless and a little smaller.
    var compact = false
    private var kind: AppButton.Kind { compact ? .ghost : .soft }
    private var size: CGFloat { compact ? 36 : touchSize }

    var body: some View {
        switch model.now?.media {
        case .episode?:
            let prev = model.episodeStep(-1), next = model.episodeStep(1)
            AppButton(kind: kind, icon: "backward.end.fill", height: size, enabled: prev != nil) {
                if let p = prev { model.playEpisode(series: p.0, p.1) }
            }.accessibilityLabel("Previous episode")
            AppButton(kind: kind, icon: "forward.end.fill", height: size, enabled: next != nil) {
                if let n = next { model.playEpisode(series: n.0, n.1) }
            }.accessibilityLabel("Next episode")
        case .movie?:
            let prev = model.movieStep(-1), next = model.movieStep(1)
            AppButton(kind: kind, icon: "backward.end.fill", height: size, enabled: prev != nil) {
                if let m = prev { model.playMovie(m.id) }
            }.accessibilityLabel("Previous movie")
            AppButton(kind: kind, icon: "forward.end.fill", height: size, enabled: next != nil) {
                if let m = next { model.playMovie(m.id) }
            }.accessibilityLabel("Next movie")
        case .live?, .custom?:
            AppButton(kind: kind, icon: "backward.end.fill", height: size) { model.switchChannel(-1) }.accessibilityLabel("Previous channel")
            AppButton(kind: kind, icon: "forward.end.fill", height: size) { model.switchChannel(1) }.accessibilityLabel("Next channel")
        default:
            EmptyView()
        }
    }
}

/// Mute button and volume slider.
struct VolumeControls: View {
    @EnvironmentObject var model: AppModel
    var sliderWidth: CGFloat? = nil

    var body: some View {
        HStack(spacing: 6) {
            AppButton(kind: .ghost, icon: model.settings.muted ? "speaker.slash.fill" : "speaker.wave.2.fill") { model.toggleMute() }
                .accessibilityLabel(model.settings.muted ? "Unmute" : "Mute")
            Slider(value: Binding(get: { model.settings.volume }, set: { model.setVolume($0) }), in: 0...100)
                .frame(width: sliderWidth)
        }
    }
}

/// The big player over the Live, Movies or Series tab.
struct PlayerPage: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                AppButton(icon: "arrow.left", label: "Back") {
                    model.playerPage = false
                }
                if let now = model.now {
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 10) {
                            Text(now.title).font(.system(size: 17, weight: .bold)).foregroundStyle(Theme.text).lineLimit(1)
                            ResolutionBadge()
                        }
                        if !now.subtitle.isEmpty {
                            Text(now.subtitle).font(.system(size: 13)).foregroundStyle(Theme.muted).lineLimit(1)
                        }
                    }
                }
            }
            GeometryReader { geo in
                let h = min(geo.size.height, geo.size.width * 9 / 16 + controlsHeight)
                PlayerCard(idle: "Loading…").frame(height: h)
            }
            .padding(.bottom, 12)
        }
    }
}

/// The movie or episode playing, shown small (Continue watching, series
/// artwork): play/pause in the middle, progress at the bottom, tap the
/// video to open the big player.
struct MiniPlayer: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer
    var radius: CGFloat = 10

    var body: some View {
        let tl = player.timeline
        VStack(spacing: 0) {
            ZStack {
                PlayerSurface()
                    .contentShape(Rectangle())
                    .onTapGesture { model.playerPage = true }
                Button(action: model.togglePause) {
                    Image(systemName: tl?.paused ?? false ? "play.fill" : "pause.fill")
                        .font(.system(size: 20, weight: .bold))
                        .foregroundStyle(Theme.bg)
                        .frame(width: 54, height: 54)
                        .background(Circle().fill(Theme.accent))
                }
                .buttonStyle(PressStyle())
            }
            .clipShape(UnevenRoundedRectangle(topLeadingRadius: radius, topTrailingRadius: radius))
            ProgressLine(fraction: tl.map { $0.pos / max($0.end, 1) } ?? 0, height: 4)
        }
    }
}

/// Full screen: only the video; tap to show or hide the controls.
struct FullscreenPlayer: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer
    @State private var controls = true
    @State private var hideTask: Task<Void, Never>?

    var body: some View {
        ZStack(alignment: .bottom) {
            Color.black.ignoresSafeArea()
            PlayerSurface(fullscreen: true).ignoresSafeArea()
            if controls {
                // Slides up from the bottom: Back to the tabs, title, seek
                // row and controls. Touching it keeps it up a little longer.
                VStack(alignment: .leading, spacing: 12) {
                    HStack(spacing: 14) {
                        AppButton(kind: .soft, icon: "chevron.down", label: "Back") { model.fullscreen = false }
                            .accessibilityLabel("Back to the app")
                        if let now = model.now {
                            VStack(alignment: .leading, spacing: 2) {
                                HStack(spacing: 10) {
                                    Text(now.title).font(.system(size: 17, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                                    ResolutionBadge()
                                }
                                if !now.subtitle.isEmpty {
                                    Text(now.subtitle).font(.system(size: 13)).foregroundStyle(Theme.muted).lineLimit(1)
                                }
                            }
                        }
                        Spacer()
                    }
                    SeekRow()
                    ControlRow(fullscreen: true)
                }
                .padding(18)
                .background(RoundedRectangle(cornerRadius: 16).fill(Theme.card.opacity(0.94)))
                .padding(.horizontal, 20)
                .padding(.bottom, 16)
                .contentShape(Rectangle())
                .simultaneousGesture(TapGesture().onEnded { show(true) })
                .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .contentShape(Rectangle())
        .onTapGesture { show(!controls) }
        .gesture(DragGesture(minimumDistance: 40).onEnded { g in
            // Swipe down to leave full screen; left / right to change channel.
            if g.translation.height > 120 && abs(g.translation.width) < 80 {
                model.fullscreen = false
            } else if !player.isVod && abs(g.translation.width) > 120 {
                model.switchChannel(g.translation.width < 0 ? 1 : -1)
            }
        })
        .onAppear {
            show(true)
            Orientation.landscape(true)
        }
        .onDisappear { Orientation.landscape(false) }
        // The controls stay up while the Picture panel is open.
        .onChange(of: model.pictureOpen) { _, _ in show(true) }
        .statusBarHidden()
        .persistentSystemOverlays(.hidden)
    }

    private func show(_ on: Bool) {
        withAnimation(.easeInOut(duration: 0.2)) { controls = on }
        hideTask?.cancel()
        if on {
            hideTask = Task {
                try? await Task.sleep(nanoseconds: 4_000_000_000)
                if !Task.isCancelled && !model.pictureOpen { withAnimation { controls = false } }
            }
        }
    }
}
