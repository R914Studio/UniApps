import SwiftUI

// The Live tab: categories, the channel list, and a side panel with the
// preview, Watch / Catch-up and the schedule. The three sections can be
// resized with the dividers between them. Port of the Windows app's ui/live.rs.

private let rowHeight: CGFloat = 74
private let minCategories: CGFloat = 170
private let minPanel: CGFloat = 280
private let minList: CGFloat = 300

struct LiveView: View {
    @EnvironmentObject var model: AppModel
    @AppStorage("liveCategoriesWidth") private var catsWidth = 240.0
    @AppStorage("livePanelWidth") private var panelWidth = 340.0

    var body: some View {
        GeometryReader { geo in
            let guide = model.liveGuide
            let narrow = geo.size.width < 1000
            let room = geo.size.width - minList - 40
            let panelW = guide ? 0 : min(max(panelWidth, minPanel), max(room - catsWidth, minPanel))
            let catsW = min(max(catsWidth, minCategories), max(room - panelW, minCategories))
            if narrow {
                // Portrait: categories as chips, list and panel side by side.
                HStack(spacing: 0) {
                    if guide {
                        VStack(spacing: 14) { CategoryChips(); GuideView() }
                    } else {
                        ChannelList(narrow: true)
                        let maxPanel = Double(geo.size.width - minList - 20)
                        ResizeHandle { panelWidth = min(max(panelWidth - $0, Double(minPanel)), maxPanel) }
                        LivePanel().frame(width: CGFloat(min(max(panelWidth, Double(minPanel)), maxPanel)))
                    }
                }
            } else {
                HStack(spacing: 0) {
                    CategoriesCard().frame(width: catsW)
                    ResizeHandle { catsWidth = min(max(catsW + $0, minCategories), room - panelW) }
                    if guide {
                        GuideView()
                    } else {
                        ChannelList()
                        ResizeHandle { panelWidth = min(max(panelW - $0, minPanel), room - catsW) }
                        LivePanel().frame(width: panelW)
                    }
                }
            }
        }
    }
}

/// A divider between two sections; drag it sideways to resize them.
struct ResizeHandle: View {
    let moved: (Double) -> Void
    @State private var last: CGFloat = 0
    @State private var active = false

    var body: some View {
        Capsule()
            .fill(active ? Theme.accent : Theme.lineStronger.opacity(0.6))
            .frame(width: active ? 4 : 3, height: 54)
            .frame(width: 20)
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 2)
                .onChanged { g in
                    active = true
                    moved(Double(g.translation.width - last))
                    last = g.translation.width
                }
                .onEnded { _ in
                    active = false
                    last = 0
                })
            .animation(.easeOut(duration: 0.15), value: active)
            .accessibilityLabel("Resize")
    }
}

// MARK: - Categories

struct CategoriesCard: View {
    @EnvironmentObject var model: AppModel
    @State private var dropTarget: String?

    var body: some View {
        let cats = model.orderedLiveCategories
        let searching = !(model.search[.live] ?? "").trimmingCharacters(in: .whitespaces).isEmpty
        VStack(alignment: .leading, spacing: 8) {
            Text("CATEGORIES").font(.system(size: 12, weight: .semibold)).foregroundStyle(Theme.muted)
                .padding(.horizontal, 10).padding(.top, 6)
            ScrollView {
                LazyVStack(spacing: 2) {
                    row(.all, "All channels", model.catalog?.live.count ?? 0, icon: "list.bullet", on: !searching && model.liveFilter == .all)
                    row(.favourites, "Favourites", model.settings.channels.filter { $0.customURL.isEmpty }.count,
                        icon: "star", on: !searching && model.liveFilter == .favourites)
                    ForEach(Array(cats.enumerated()), id: \.element.id) { i, c in
                        row(.category(c.id), c.name, c.count, icon: nil, on: !searching && model.liveFilter == .category(c.id))
                            .overlay(alignment: .top) {
                                if dropTarget == c.id { Capsule().fill(Theme.accent).frame(height: 3).offset(y: -2) }
                            }
                            .dropDestination(for: String.self) { items, _ in
                                guard let id = items.first, let from = cats.firstIndex(where: { $0.id == id }) else { return false }
                                withAnimation(.spring(duration: 0.3)) { model.moveLiveCategory(from: from, to: i) }
                                return true
                            } isTargeted: { dropTarget = $0 ? c.id : (dropTarget == c.id ? nil : dropTarget) }
                    }
                }
            }
            .scrollIndicators(.hidden)
        }
        .padding(10)
        .background(RoundedRectangle(cornerRadius: 14).fill(Theme.card))
        .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Theme.line))
    }

    /// One row; provider categories get a grip on the left to drag them.
    private func row(_ filter: Filter, _ name: String, _ count: Int, icon: String?, on: Bool) -> some View {
        HStack(spacing: 8) {
            if let icon {
                Image(systemName: icon).font(.system(size: 13)).foregroundStyle(on ? Theme.accent : Theme.muted).frame(width: 30)
            } else if case .category(let id) = filter {
                Image(systemName: "line.3.horizontal").font(.system(size: 13, weight: .semibold)).foregroundStyle(Theme.disabled)
                    .frame(width: 30, height: 44)
                    .contentShape(Rectangle())
                    .draggable(id) {
                        Text(name).font(.system(size: 15, weight: .semibold)).padding(.horizontal, 16).padding(.vertical, 12)
                            .background(RoundedRectangle(cornerRadius: 9).fill(Theme.raised))
                            .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(Theme.accent, lineWidth: 1.5))
                    }
                    .accessibilityLabel("Drag to move \(name)")
            }
            Text(name).font(.system(size: 15, weight: on ? .semibold : .regular))
                .foregroundStyle(on ? Theme.accent : Theme.text).lineLimit(2)
            Spacer(minLength: 4)
            Text(group(count)).font(.system(size: 12)).foregroundStyle(on ? Theme.accent : Theme.muted)
        }
        .padding(.trailing, 10)
        .frame(minHeight: 46)
        .background(RoundedRectangle(cornerRadius: 9).fill(on ? Theme.accentSoft : Color.clear))
        .contentShape(Rectangle())
        .onTapGesture {
            model.liveFilter = filter
            model.search[.live] = ""
        }
    }
}

/// Portrait: All, Favourites and the categories as a sideways chip row.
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
    /// Portrait: the categories are a chip row here instead of a column.
    var narrow = false

    private func headerButtons(labels: Bool) -> some View {
        HStack(spacing: 10) {
            Menu {
                ForEach(LiveSort.allCases, id: \.self) { s in
                    Button { model.liveSort = s } label: {
                        if model.liveSort == s { Label(s.rawValue, systemImage: "checkmark") } else { Text(s.rawValue) }
                    }
                }
            } label: {
                AppButton(icon: "arrow.up.arrow.down", label: labels ? "Sort: \(model.liveSort.rawValue)" : "", height: 40) {}
                    .allowsHitTesting(false)
            }
            AppButton(icon: "calendar", label: labels ? "TV guide" : "", height: 40) { model.liveGuide = true }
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
        VStack(alignment: .leading, spacing: 14) {
            if narrow { CategoryChips() }
            HStack(spacing: 12) {
                Text(title).font(.system(size: 21, weight: .bold)).foregroundStyle(Theme.text).lineLimit(1)
                Circle().fill(Theme.live).frame(width: 8, height: 8)
                TimelineView(.periodic(from: .now, by: 30)) { _ in
                    Text("Live now · \(clock(nowSecs()))").font(.system(size: 13)).foregroundStyle(Theme.muted)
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
        HStack(spacing: 14) {
            Text("\(stream.num)").font(.system(size: 13)).foregroundStyle(Theme.muted).frame(width: 44, alignment: .leading)
            ChannelLogo(stream: stream, size: 50)
            VStack(alignment: .leading, spacing: 3) {
                Text(stream.title).font(.system(size: 15, weight: .bold)).foregroundStyle(Theme.text).lineLimit(2)
                if !stream.quality.isEmpty {
                    Text(stream.quality).font(.system(size: 11, weight: .semibold)).foregroundStyle(Theme.muted)
                }
            }
            Spacer(minLength: 4)
            StarButton(on: fav) { model.toggleQuick(stream.id) }
        }
        .padding(.leading, 18)
        .padding(.trailing, 10)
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

    var body: some View {
        let stream = model.liveSelected.flatMap { model.catalog?.live($0) }
        VStack(alignment: .leading, spacing: 12) {
            preview(stream)
                .aspectRatio(16 / 9, contentMode: .fit)
                .clipShape(RoundedRectangle(cornerRadius: 10))
            VolumeControls()
            if let s = stream {
                Text(s.quality.isEmpty ? "Channel \(s.num)" : "Channel \(s.num) · \(s.quality)")
                    .font(.system(size: 12)).foregroundStyle(Theme.muted)
                HStack(spacing: 10) {
                    Text(s.title).font(.system(size: 21, weight: .bold)).foregroundStyle(Theme.text).lineLimit(2)
                    if model.now?.media == .live(s.id) { ResolutionBadge() }
                }
                HStack(spacing: 10) {
                    AccentButton(label: "Watch") { model.watchLive(s.id) }
                    AppButton(kind: .soft, icon: "clock.arrow.circlepath", label: "Catch-up", height: 48, enabled: s.archiveDays > 0) {
                        model.liveCatchup.toggle()
                    }
                    .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(model.liveCatchup && s.archiveDays > 0 ? Theme.accent : .clear))
                }
                Rectangle().fill(Theme.line).frame(height: 1)
                Schedule(stream: s, catchup: model.liveCatchup && s.archiveDays > 0)
            } else {
                Spacer()
            }
        }
        .padding(16)
        .background(RoundedRectangle(cornerRadius: 14).fill(Theme.card))
        .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Theme.line))
    }

    @ViewBuilder private func preview(_ stream: LiveStream?) -> some View {
        if let s = stream, model.now?.media == .live(s.id), player.isPlaying || model.reconnecting {
            ZStack(alignment: .topLeading) {
                PlayerSurface()
                Badge(text: "● LIVE").padding(10)
            }
            .contentShape(Rectangle())
            .onTapGesture(count: 2) { model.fullscreen = true }
        } else if let s = stream {
            ZStack {
                Color.black
                ChannelLogo(stream: s, size: 76)
                Text("Tap the channel to preview").font(.system(size: 12)).foregroundStyle(Theme.muted)
                    .frame(maxHeight: .infinity, alignment: .bottom).padding(.bottom, 12)
            }
        } else {
            ZStack {
                Color.black
                Text("Pick a channel").font(.system(size: 17)).foregroundStyle(Theme.muted)
            }
        }
    }
}

/// Upcoming programmes, or past ones to replay (catch-up).
struct Schedule: View {
    @EnvironmentObject var model: AppModel
    let stream: LiveStream
    let catchup: Bool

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
                            if catchup { model.playCatchup(stream.id, p) } else if onNow { model.watchLive(stream.id) }
                        }
                    }
                }
            }
            .scrollIndicators(.hidden)
        }
    }
}

// MARK: - TV guide

private let guideChannelColumn: CGFloat = 210
private let guideRowHeight: CGFloat = 64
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
            HStack(spacing: 14) {
                Text("TV guide").font(.system(size: 21, weight: .bold)).foregroundStyle(Theme.text)
                Text(model.guide.map { "\(dayLabel(now)) · \(clock(now)) · \($0.channels) channels with programme info" } ?? "Downloading the guide…")
                    .font(.system(size: 13)).foregroundStyle(Theme.muted).lineLimit(1)
                Spacer()
                AppButton(icon: "list.bullet", label: "Channel list", height: 40) { model.liveGuide = false }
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
            Text("Channels").font(.system(size: 12, weight: .semibold)).foregroundStyle(Theme.muted)
                .frame(width: guideChannelColumn - 16, alignment: .leading).padding(.leading, 16)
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
            HStack(spacing: 10) {
                ChannelLogo(stream: s, size: 40)
                Text(s.title).font(.system(size: 13, weight: .bold)).foregroundStyle(Theme.text).lineLimit(2)
                Spacer(minLength: 0)
            }
            .padding(.leading, 12)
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
