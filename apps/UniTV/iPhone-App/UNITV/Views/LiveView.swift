import SwiftUI

// The Live tab on the phone: categories as a chip row, the channel list,
// and over it the picked channel's preview with Watch, Catch-up and its
// schedule (in a sheet). Port of the Windows app's ui/live.rs, stacked for a
// phone held upright.

private let rowHeight: CGFloat = 62

struct LiveView: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        if model.liveGuide {
            VStack(spacing: 12) { CategoryChips(); GuideView() }
        } else {
            VStack(spacing: 12) {
                if model.liveSelected.flatMap({ model.catalog?.live($0) }) != nil { LivePanel() }
                ChannelList()
            }
        }
    }
}

/// All, Favourites and the categories as a sideways chip row.
struct CategoryChips: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        let searching = !(model.search[.live] ?? "").trimmingCharacters(in: .whitespaces).isEmpty
        ScrollView(.horizontal) {
            HStack(spacing: 8) {
                Chip(label: "All channels", on: !searching && model.liveFilter == .all) { pick(.all) }
                Chip(label: "★ Favourites", on: !searching && model.liveFilter == .favourites) { pick(.favourites) }
                ForEach(model.orderedLiveCategories) { c in
                    Chip(label: c.name, on: !searching && model.liveFilter == .category(c.id)) { pick(.category(c.id)) }
                }
            }
            .padding(.vertical, 2)
        }
        .scrollIndicators(.hidden)
    }

    private func pick(_ f: Filter) {
        model.liveFilter = f
        model.search[.live] = ""
    }
}

// MARK: - Channel list

struct ChannelList: View {
    @EnvironmentObject var model: AppModel

    private func headerButtons(labels: Bool) -> some View {
        HStack(spacing: 10) {
            Menu {
                ForEach(LiveSort.allCases, id: \.self) { s in
                    Button { model.liveSort = s } label: {
                        if model.liveSort == s { Label(s.rawValue, systemImage: "checkmark") } else { Text(s.rawValue) }
                    }
                }
            } label: {
                AppButton(icon: "arrow.up.arrow.down", label: labels ? "Sort" : "", height: 38) {}
                    .allowsHitTesting(false)
            }
            AppButton(icon: "calendar", label: labels ? "Guide" : "", height: 38) { model.liveGuide = true }
                .accessibilityLabel("TV guide")
        }
    }

    private var title: String {
        let q = (model.search[.live] ?? "").trimmingCharacters(in: .whitespaces)
        if !q.isEmpty { return "Results for “\(q)”" }
        switch model.liveFilter {
        case .all: return "All channels"
        case .favourites: return "Favourites"
        case .category(let id): return model.catalog?.liveCategory(id) ?? ""
        }
    }

    var body: some View {
        let items = model.liveItems
        VStack(alignment: .leading, spacing: 10) {
            CategoryChips()
            HStack(spacing: 8) {
                Text(title).font(.system(size: 18, weight: .bold)).foregroundStyle(Theme.text).lineLimit(1)
                Circle().fill(Theme.live).frame(width: 7, height: 7)
                TimelineView(.periodic(from: .now, by: 30)) { _ in
                    Text(clock(nowSecs())).font(.system(size: 12)).foregroundStyle(Theme.muted)
                }
                Spacer(minLength: 4)
                ViewThatFits(in: .horizontal) {
                    headerButtons(labels: true)
                    headerButtons(labels: false)
                }
                .layoutPriority(1)
            }
            if items.isEmpty {
                Text(model.liveFilter == .favourites ? "No favourites yet. Tap ☆ on a channel to add it." : "No channels here.")
                    .font(.system(size: 16)).foregroundStyle(Theme.muted)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(RoundedRectangle(cornerRadius: 14).fill(Theme.card))
            } else {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(spacing: 0) {
                            ForEach(items, id: \.self) { i in
                                ChannelRow(stream: model.catalog!.live[i])
                                    .id(model.catalog!.live[i].id)
                            }
                        }
                    }
                    .scrollDismissesKeyboard(.immediately)
                    .refreshable { model.reload(force: true) }
                    .background(RoundedRectangle(cornerRadius: 14).fill(Theme.card))
                    .clipShape(RoundedRectangle(cornerRadius: 14))
                    .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Theme.line))
                    .onChange(of: model.liveSelected) { _, id in
                        if let id { withAnimation { proxy.scrollTo(id) } }
                    }
                }
            }
        }
    }
}

struct ChannelRow: View {
    @EnvironmentObject var model: AppModel
    let stream: LiveStream

    var body: some View {
        let selected = model.liveSelected == stream.id
        let fav = model.quickIndex(stream.id) != nil
        HStack(spacing: 10) {
            Text("\(stream.num)").font(.system(size: 12)).foregroundStyle(Theme.muted).frame(width: 34, alignment: .leading)
            ChannelLogo(stream: stream, size: 42)
            VStack(alignment: .leading, spacing: 3) {
                Text(stream.title).font(.system(size: 15, weight: .bold)).foregroundStyle(Theme.text).lineLimit(2)
                if !stream.quality.isEmpty {
                    Text(stream.quality).font(.system(size: 11, weight: .semibold)).foregroundStyle(Theme.muted)
                }
            }
            Spacer(minLength: 4)
            StarButton(on: fav) { model.toggleQuick(stream.id) }
        }
        .padding(.leading, 12)
        .padding(.trailing, 4)
        .frame(height: rowHeight)
        .background(selected ? Theme.accentSoft : Color.clear)
        .overlay(alignment: .leading) { if selected { Rectangle().fill(Theme.accent).frame(width: 3) } }
        .overlay(alignment: .bottom) { Rectangle().fill(Theme.line).frame(height: 1) }
        .contentShape(Rectangle())
        .onTapGesture(count: 2) { model.watchLive(stream.id) }
        .onTapGesture { select() }
        .contextMenu {
            Button { model.watchLive(stream.id) } label: { Label("Watch", systemImage: "play.fill") }
            Button { model.toggleQuick(stream.id) } label: {
                Label(fav ? "Remove from Quick Access" : "Add to Quick Access", systemImage: fav ? "star.slash" : "star")
            }
        }
    }

    private func select() {
        model.liveSelected = stream.id
        if !(model.now?.media == .live(stream.id) && model.isPlaying) {
            model.playLive(stream.id, preview: true)
        }
    }
}

/// A channel's logo on a tinted tile, or its initials until it loads.
struct ChannelLogo: View {
    let stream: LiveStream
    var size: CGFloat

    var body: some View {
        RoundedRectangle(cornerRadius: size * 0.2)
            .fill(Theme.placeholder(stream.title))
            .overlay {
                RemoteImage(url: stream.icon, size: .logo, fit: true) {
                    Text(initials(stream.title)).font(.system(size: size * 0.3, weight: .bold)).foregroundStyle(Theme.text)
                }
                .padding(size * 0.12)
            }
            .frame(width: size, height: size)
    }
}

// MARK: - Side panel

struct LivePanel: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer
    @State private var schedule = false

    var body: some View {
        let stream = model.liveSelected.flatMap { model.catalog?.live($0) }
        VStack(alignment: .leading, spacing: 10) {
            preview(stream)
                .aspectRatio(16 / 9, contentMode: .fit)
                .clipShape(RoundedRectangle(cornerRadius: 10))
            if let s = stream {
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(s.title).font(.system(size: 16, weight: .bold)).foregroundStyle(Theme.text).lineLimit(1)
                        Text(onNow(s) ?? (s.quality.isEmpty ? "Channel \(s.num)" : "Channel \(s.num) · \(s.quality)"))
                            .font(.system(size: 12)).foregroundStyle(Theme.muted).lineLimit(1)
                    }
                    Spacer(minLength: 4)
                    if model.now?.media == .live(s.id) { ResolutionBadge() }
                    AppButton(kind: .ghost, icon: "xmark", height: 36) {
                        if model.now?.preview == true { model.stop() }
                        withAnimation { model.liveSelected = nil }
                    }
                    .accessibilityLabel("Close the preview")
                }
                HStack(spacing: 8) {
                    AccentButton(label: "Watch", height: 42) { model.watchLive(s.id) }
                    AppButton(kind: .soft, icon: "list.bullet.rectangle", label: "Schedule", height: 42) {
                        model.liveCatchup = false
                        schedule = true
                    }
                    AppButton(kind: .soft, icon: "clock.arrow.circlepath", height: 42, enabled: s.archiveDays > 0) {
                        model.liveCatchup = true
                        schedule = true
                    }
                    .accessibilityLabel("Catch-up")
                }
            }
        }
        .padding(10)
        .background(RoundedRectangle(cornerRadius: 14).fill(Theme.card))
        .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Theme.line))
        .sheet(isPresented: $schedule) {
            if let s = stream { ScheduleSheet(stream: s) }
        }
    }

    /// "Now: <programme>", from the guide.
    private func onNow(_ s: LiveStream) -> String? {
        let now = nowSecs()
        return (model.guide?.programmes(s.epgID) ?? []).first { $0.start <= now && now < $0.stop }.map { "Now: \($0.title)" }
    }

    @ViewBuilder private func preview(_ stream: LiveStream?) -> some View {
        if let s = stream, model.now?.media == .live(s.id), player.isPlaying || model.reconnecting {
            ZStack(alignment: .topLeading) {
                PlayerSurface()
                Badge(text: "● LIVE").padding(8)
            }
            .contentShape(Rectangle())
            .onTapGesture(count: 2) { model.fullscreen = true }
        } else if let s = stream {
            ZStack {
                Color.black
                ChannelLogo(stream: s, size: 64)
                Text("Tap the channel to preview").font(.system(size: 12)).foregroundStyle(Theme.muted)
                    .frame(maxHeight: .infinity, alignment: .bottom).padding(.bottom, 10)
            }
        } else {
            Color.black
        }
    }
}

/// A channel's schedule, or its past programmes to replay, in a sheet.
private struct ScheduleSheet: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.dismiss) private var dismiss
    let stream: LiveStream

    var body: some View {
        let catchup = model.liveCatchup && stream.archiveDays > 0
        NavigationStack {
            VStack(alignment: .leading, spacing: 12) {
                if stream.archiveDays > 0 {
                    Picker("Show", selection: $model.liveCatchup) {
                        Text("Coming up").tag(false)
                        Text("Catch-up").tag(true)
                    }
                    .pickerStyle(.segmented)
                }
                Schedule(stream: stream, catchup: catchup) { dismiss() }
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .background(Theme.card)
            .navigationTitle(stream.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
        .presentationBackground(Theme.card)
    }
}

/// Upcoming programmes, or past ones to replay (catch-up).
struct Schedule: View {
    @EnvironmentObject var model: AppModel
    let stream: LiveStream
    let catchup: Bool
    /// After a tap starts something (closes the sheet).
    var played: () -> Void = {}

    var body: some View {
        let now = nowSecs()
        let all = model.guide?.programmes(stream.epgID) ?? []
        let shown: [Programme] = catchup
            ? all.filter { $0.stop <= now && $0.start >= now - stream.archiveDays * 86400 }.reversed()
            : Array(all.filter { $0.stop > now }.prefix(30))
        if shown.isEmpty {
            Text(catchup ? "No past programmes in the guide." : "No programme info for this channel.")
                .font(.system(size: 14)).foregroundStyle(Theme.muted)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top).padding(.top, 20)
        } else {
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(Array(shown.enumerated()), id: \.element.id) { k, p in
                        let onNow = p.start <= now && now < p.stop
                        HStack(alignment: .top, spacing: 14) {
                            Text(clock(p.start)).font(.system(size: 14)).foregroundStyle(onNow ? Theme.accent : Theme.muted).frame(width: 46, alignment: .leading)
                            VStack(alignment: .leading, spacing: 3) {
                                Text(p.title).font(.system(size: 15, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(2)
                                Text(catchup ? "\(dayLabel(p.start)) · \(p.minutes) min" : onNow ? "On now" : k <= 1 ? "Up next" : "Later")
                                    .font(.system(size: 12)).foregroundStyle(Theme.muted)
                                if onNow { ProgressLine(fraction: p.progress(now)).frame(maxWidth: 160) }
                            }
                            Spacer(minLength: 0)
                        }
                        .padding(.vertical, 11)
                        .overlay(alignment: .bottom) { Rectangle().fill(Theme.line).frame(height: 1) }
                        .contentShape(Rectangle())
                        .onTapGesture {
                            if catchup { model.playCatchup(stream.id, p); played() } else if onNow { model.watchLive(stream.id); played() }
                        }
                    }
                }
            }
            .scrollIndicators(.hidden)
        }
    }
}

// MARK: - TV guide

private let guideChannelColumn: CGFloat = 116
private let guideRowHeight: CGFloat = 58
private let guideRuler: CGFloat = 36
/// Width of one minute.
private let pxPerMinute: CGFloat = 4.4

/// The TV guide grid: channels down the side (pinned), time across.
/// Swipe sideways to move in time, up and down for more channels.
struct GuideView: View {
    @EnvironmentObject var model: AppModel
    @State private var offset: CGFloat = 0
    @State private var dragStart: CGFloat?

    var body: some View {
        let now = nowSecs()
        let t0 = now - now % 1800 - 1800
        let span = CGFloat(26 * 60) * pxPerMinute
        let items = model.liveItems
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 10) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("TV guide").font(.system(size: 18, weight: .bold)).foregroundStyle(Theme.text)
                    Text(model.guide.map { "\(dayLabel(now)) · \(clock(now)) · \($0.channels) channels" } ?? "Downloading the guide…")
                        .font(.system(size: 12)).foregroundStyle(Theme.muted).lineLimit(1)
                }
                Spacer()
                AppButton(icon: "list.bullet", label: "Channels", height: 38) { model.liveGuide = false }
            }
            GeometryReader { geo in
                let visible = geo.size.width - guideChannelColumn
                let maxOffset = max(span - visible, 0)
                VStack(spacing: 0) {
                    ruler(t0: t0, now: now, width: visible)
                    ScrollView {
                        LazyVStack(spacing: 0) {
                            ForEach(items, id: \.self) { i in
                                guideRow(model.catalog!.live[i], t0: t0, now: now, width: visible)
                            }
                        }
                    }
                }
                .clipShape(RoundedRectangle(cornerRadius: 14))
                .background(RoundedRectangle(cornerRadius: 14).fill(Theme.card))
                .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Theme.line))
                .simultaneousGesture(DragGesture(minimumDistance: 12)
                    .onChanged { g in
                        guard abs(g.translation.width) > abs(g.translation.height) else { return }
                        let start = dragStart ?? offset
                        dragStart = start
                        offset = min(max(start - g.translation.width, 0), maxOffset)
                    }
                    .onEnded { _ in dragStart = nil })
            }
        }
    }

    private func x(_ t: Int, _ t0: Int) -> CGFloat { CGFloat(t - t0) / 60 * pxPerMinute - offset }

    private func ruler(t0: Int, now: Int, width: CGFloat) -> some View {
        HStack(spacing: 0) {
            Text("Channels").font(.system(size: 11, weight: .semibold)).foregroundStyle(Theme.muted)
                .frame(width: guideChannelColumn - 10, alignment: .leading).padding(.leading, 10)
            ZStack(alignment: .leading) {
                ForEach(0..<53, id: \.self) { k in
                    let t = t0 + k * 1800
                    Text(clock(t) == "00:00" ? dayLabel(t) : clock(t)).font(.system(size: 12, weight: .semibold)).foregroundStyle(Theme.muted)
                        .fixedSize()
                        .offset(x: x(t, t0) + 6)
                }
                Badge(text: clock(now), fill: Theme.accent, color: Theme.bg).offset(x: x(now, t0) - 22)
            }
            .frame(width: width, height: guideRuler, alignment: .leading)
            .clipped()
        }
        .background(Theme.surface)
    }

    private func guideRow(_ s: LiveStream, t0: Int, now: Int, width: CGFloat) -> some View {
        let t1 = t0 + 26 * 3600
        let progs = (model.guide?.programmes(s.epgID) ?? []).filter { $0.stop > t0 && $0.start < t1 }
        return HStack(spacing: 0) {
            HStack(spacing: 6) {
                ChannelLogo(stream: s, size: 30)
                Text(s.title).font(.system(size: 11, weight: .bold)).foregroundStyle(Theme.text).lineLimit(2)
                Spacer(minLength: 0)
            }
            .padding(.leading, 8)
            .frame(width: guideChannelColumn, height: guideRowHeight)
            .background(Theme.card)
            .contentShape(Rectangle())
            .onTapGesture { model.watchLive(s.id) }
            ZStack(alignment: .leading) {
                if progs.isEmpty {
                    Text("No programme info").font(.system(size: 12)).foregroundStyle(Theme.disabled).padding(.leading, 14)
                }
                ForEach(progs) { p in
                    let onNow = p.start <= now && now < p.stop
                    let replay = p.stop <= now && s.archiveDays > 0 && p.start >= now - s.archiveDays * 86400
                    let x0 = x(max(p.start, t0), t0), x1 = x(min(p.stop, t1), t0)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(p.title).font(.system(size: 13, weight: .semibold)).lineLimit(1)
                            .foregroundStyle(p.stop <= now && !replay ? Theme.muted : Theme.text)
                        Text("\(clock(p.start))–\(clock(p.stop))\(replay ? " · Catch-up" : "")").font(.system(size: 11)).foregroundStyle(Theme.muted).lineLimit(1)
                    }
                    .padding(.horizontal, 10)
                    .frame(width: max(x1 - x0 - 4, 2), height: guideRowHeight - 12, alignment: .leading)
                    .background(RoundedRectangle(cornerRadius: 8).fill(onNow ? Theme.accentSoft : Theme.raised))
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(onNow ? Theme.selectedLine : .clear))
                    .offset(x: x0 + 2)
                    .onTapGesture {
                        if onNow { model.watchLive(s.id) } else if replay { model.playCatchup(s.id, p) }
                    }
                }
                Rectangle().fill(Theme.accent).frame(width: 2, height: guideRowHeight).offset(x: x(now, t0))
            }
            .frame(width: width, height: guideRowHeight, alignment: .leading)
            .clipped()
        }
        .overlay(alignment: .bottom) { Rectangle().fill(Theme.line).frame(height: 1) }
    }
}
