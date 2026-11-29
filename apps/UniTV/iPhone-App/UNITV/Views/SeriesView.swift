import SwiftUI

// The Series tab, laid out like Movies: a sliding banner with the picked
// series and those with new episodes (Resume, trailer, favourite), the
// banner series' seasons with their episodes in a row that slides
// sideways, then all series as posters with category chips and sorting.
// Port of the Windows app's ui/series.rs. Same file in the iPad and iPhone apps.

struct SeriesView: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        let searching = !(model.search[.series] ?? "").trimmingCharacters(in: .whitespaces).isEmpty
        let items = model.seriesItems
        let shown = searching ? nil : model.seriesInBanner
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: phoneLayout ? 20 : 26) {
                    if let s = shown {
                        SeriesBanner().id("top")
                        SeasonsAndEpisodes(series: s)
                    }
                    if !searching {
                        SeriesContinueWatching { id in
                            // Show the series at the top, with its seasons and episodes.
                            model.seriesSelected = id
                            withAnimation { proxy.scrollTo("top", anchor: .top) }
                        }
                    }
                    HStack {
                        SectionTitle(title: searching ? "Results" : "All series", count: items.count)
                        Spacer()
                        AppButton(icon: "arrow.up.arrow.down",
                                  label: phoneLayout ? (model.seriesSort == .added ? "Updated" : model.seriesSort.rawValue)
                                      : "Sort: \(model.seriesSort == .added ? "Recently updated" : model.seriesSort.rawValue)",
                                  height: phoneLayout ? 36 : 40) {
                            model.seriesSort = model.seriesSort.next
                        }
                        .accessibilityLabel("Sort: \(model.seriesSort == .added ? "Recently updated" : model.seriesSort.rawValue)")
                    }
                    if !searching {
                        FilterChips(categories: model.catalog?.seriesCategories ?? [], favourites: model.library.favSeries.count,
                                    selection: $model.seriesFilter)
                    }
                    if items.isEmpty {
                        Text(model.seriesFilter == .favourites && !searching ? "No favourite series yet. Tap ☆ on a series to add it." : "No series here.")
                            .font(.system(size: 16)).foregroundStyle(Theme.muted).multilineTextAlignment(.center)
                            .frame(maxWidth: .infinity, minHeight: 120)
                    } else {
                        LazyVGrid(columns: seriesColumns, spacing: phoneLayout ? 16 : 22) {
                            ForEach(items, id: \.self) { i in
                                let s = model.catalog!.series[i]
                                SeriesPoster(series: s, selected: s.id == shown?.id) {
                                    // Picked from the search results: close the search so the banner shows it.
                                    if searching { model.closeSearch() }
                                    model.seriesSelected = s.id
                                    DispatchQueue.main.async { withAnimation { proxy.scrollTo("top", anchor: .top) } }
                                }
                            }
                        }
                    }
                }
                .padding(.bottom, 30)
            }
            .scrollIndicators(.hidden)
            .scrollDismissesKeyboard(.immediately)
            .refreshable { model.reload(force: true) }
        }
    }
}

/// What Resume plays: the last episode if unfinished, else the one after
/// it, else the first. With its label ("Resume S1 · E3").
@MainActor
func resumeTarget(_ model: AppModel, _ series: Series, _ info: SeriesInfo) -> (Episode, String)? {
    let last = model.library.lastEpisode[series.id].flatMap { info.episode($0) }
    var pick: (Episode, String)?
    if let last, model.library.progress[episodeKey(last.id)]?.finished == true {
        pick = info.next(after: last.id).map { ($0, "Play") } ?? (last, "Watch again")
    } else if let last {
        pick = (last, "Resume")
    } else if let first = info.first() {
        pick = (first, "Play")
    }
    guard let pick else { return nil }
    return (pick.0, "\(pick.1) S\(pick.0.season) · E\(pick.0.num)")
}

/// One page of the Series banner: the series' picture (or the video, when
/// one of its episodes plays), its details, Resume, trailer and ☆.
struct SeriesHero: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer
    let series: Series

    var body: some View {
        let info = model.seriesInfo(series.id)
        let target = info.flatMap { resumeTarget(model, series, $0) }
        let playing: Bool = { if case .episode(let sid, _)? = model.now?.media { return sid == series.id && player.isPlaying }; return false }()
        let bg = Color(hex: 0x18141C)
        Group {
            if phoneLayout {
                VStack(alignment: .leading, spacing: 0) {
                    art(playing: playing)
                        .aspectRatio(16 / 9, contentMode: .fit)
                        .clipped()
                    details(info: info, target: target, playing: playing).padding(14)
                }
            } else {
                HStack(spacing: 0) {
                    details(info: info, target: target, playing: playing)
                        .padding(40)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    art(playing: playing)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .clipped()
                        .overlay(alignment: .leading) {
                            if !playing {
                                LinearGradient(colors: [bg, .clear], startPoint: .leading, endPoint: .trailing).frame(width: 90)
                            }
                        }
                }
            }
        }
        .frame(maxHeight: .infinity, alignment: .top)
        .background(bg)
        .clipShape(RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(Theme.line))
    }

    @ViewBuilder private func art(playing: Bool) -> some View {
        if playing {
            MiniPlayer(radius: phoneLayout ? 0 : 12)
                .padding(phoneLayout ? 0 : 14)
        } else {
            Color.clear.overlay {
                RemoteImage(url: series.backdrop.isEmpty ? series.cover : series.backdrop,
                            size: series.backdrop.isEmpty ? .poster : .backdrop) { Theme.placeholder(series.title) }
            }
            .overlay(alignment: .bottom) {
                if phoneLayout {
                    LinearGradient(colors: [.clear, Color(hex: 0x18141C)], startPoint: .top, endPoint: .bottom).frame(height: 60)
                }
            }
        }
    }

    private func details(info: SeriesInfo?, target: (Episode, String)?, playing: Bool) -> some View {
        VStack(alignment: .leading, spacing: phoneLayout ? 8 : 12) {
            if nowSecs() - series.lastModified < bannerNewSecs {
                Badge(text: "New episodes this week", fill: Theme.accentSoft, color: Theme.accent)
            }
            Text(series.title).font(.system(size: phoneLayout ? 24 : 40, weight: .bold)).foregroundStyle(Theme.text)
                .lineLimit(2).minimumScaleFactor(0.7)
            HStack(spacing: phoneLayout ? 10 : 14) {
                if !series.year.isEmpty { Text(series.year) }
                if let g = series.genre.split(separator: ",").first { Text(g.trimmingCharacters(in: .whitespaces)).lineLimit(1) }
                if let info { Text(info.seasons.count == 1 ? "1 season" : "\(info.seasons.count) seasons") }
                if series.rating > 0 { Text(String(format: "★ %.1f", series.rating)) }
            }
            .font(.system(size: phoneLayout ? 12 : 13)).foregroundStyle(Theme.muted)
            if playing, let now = model.now {
                Text("Now playing · \(now.title.components(separatedBy: " · ").last ?? "") · \(now.subtitle)")
                    .font(.system(size: 13, weight: .semibold)).foregroundStyle(Theme.accent).lineLimit(1)
            }
            Text(series.plot).font(.system(size: phoneLayout ? 14 : 15)).foregroundStyle(Theme.text.opacity(0.85)).lineLimit(3)
            Spacer(minLength: 0)
            HStack(spacing: phoneLayout ? 8 : 10) {
                AccentButton(label: target?.1 ?? (info == nil ? "Loading episodes…" : "No episodes"),
                             height: phoneLayout ? 46 : 48, enabled: target != nil) {
                    if let t = target { model.playEpisode(series: series.id, t.0) }
                }
                .frame(maxWidth: phoneLayout ? .infinity : 320)
                if !series.trailer.isEmpty {
                    AppButton(kind: .soft, icon: "film", height: phoneLayout ? 46 : 48) { openTrailer(series.trailer) }
                        .accessibilityLabel("Trailer")
                }
                StarButton(on: model.library.isFavSeries(series.id), size: phoneLayout ? 46 : 48) { model.library.toggleFavSeries(series.id) }
                    .background(RoundedRectangle(cornerRadius: 10).fill(Theme.raised))
            }
        }
    }
}

/// Under the banner: the season chips and that season's episodes in a row
/// that scrolls sideways; picking another season slides its episodes in.
struct SeasonsAndEpisodes: View {
    @EnvironmentObject var model: AppModel
    let series: Series
    /// Which way the episodes slide in (the later season comes from the right).
    @State private var forward = true

    var body: some View {
        let info = model.seriesInfo(series.id)
        VStack(alignment: .leading, spacing: 12) {
            if let info, !info.seasons.isEmpty {
                let target = resumeTarget(model, series, info)
                let season = model.seriesSeason.flatMap { n in info.seasons.contains { $0.0 == n } ? n : nil }
                    ?? target?.0.season ?? info.seasons[0].0
                let episodes = info.seasons.first { $0.0 == season }?.1 ?? []
                SectionTitle(title: "Episodes", count: episodes.count)
                ScrollView(.horizontal) {
                    HStack(spacing: 8) {
                        ForEach(info.seasons.map(\.0), id: \.self) { n in
                            Chip(label: n == 0 ? "Specials" : "Season \(n)", on: n == season) {
                                guard n != season else { return }
                                forward = n > season
                                withAnimation(.easeInOut(duration: 0.3)) { model.seriesSeason = n }
                            }
                        }
                    }
                    .padding(.vertical, 2)
                }
                .scrollIndicators(.hidden)
                ScrollView(.horizontal) {
                    LazyHStack(alignment: .top, spacing: phoneLayout ? 12 : 16) {
                        ForEach(episodes) { ep in
                            EpisodeCard(series: series, episode: ep, current: ep.id == target?.0.id)
                        }
                    }
                    .padding(.vertical, 2)
                }
                .scrollIndicators(.hidden)
                .id("\(series.id)-\(season)")
                .transition(.push(from: forward ? .trailing : .leading))
            } else if info == nil {
                SectionTitle(title: "Episodes")
                ProgressView().padding(.vertical, 20)
            }
        }
        .clipped()
    }
}

/// One episode: its picture (or "E3"), progress, title, length and the
/// download button. Tap to play.
struct EpisodeCard: View {
    @EnvironmentObject var model: AppModel
    let series: Series
    let episode: Episode
    let current: Bool

    var body: some View {
        let w = episodeCardWidth
        let progress = model.library.progress[episodeKey(episode.id)]
        VStack(alignment: .leading, spacing: 8) {
            ZStack {
                RemoteImage(url: episode.image, size: .poster) { Theme.placeholder(series.title) }
                Image(systemName: "play.fill").font(.system(size: 15, weight: .bold))
                    .foregroundStyle(current ? Theme.bg : .white)
                    .frame(width: 42, height: 42)
                    .background(Circle().fill(current ? Theme.accent : Color.black.opacity(0.7)))
            }
            .frame(width: w, height: w * 9 / 16)
            .overlay(alignment: .topLeading) { Badge(text: "E\(episode.num)").padding(8) }
            .overlay(alignment: .bottom) {
                if let p = progress, p.pos > 0 { ProgressLine(fraction: p.finished ? 1 : p.fraction).padding(8) }
            }
            .clipShape(RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(current ? Theme.accent : .clear, lineWidth: 2))
            HStack(alignment: .top, spacing: 4) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(episode.title).font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(current ? Theme.accent : Theme.text).lineLimit(2)
                    if episode.durationSecs > 0 {
                        Text(formatMinutes(Double(episode.durationSecs))).font(.system(size: 12)).foregroundStyle(Theme.muted)
                    }
                }
                Spacer(minLength: 0)
                DownloadButton(id: episodeKey(episode.id), height: 36) { model.downloadEpisode(series: series.id, episode) }
            }
            .frame(width: w)
        }
        .contentShape(Rectangle())
        .onTapGesture { model.playEpisode(series: series.id, episode) }
        .contextMenu {
            Button { model.playEpisode(series: series.id, episode) } label: { Label("Play", systemImage: "play.fill") }
            Button { model.playEpisode(series: series.id, episode, fromStart: true) } label: {
                Label("Play from the start", systemImage: "backward.end")
            }
            if model.downloads.item(episodeKey(episode.id)) == nil {
                Button { model.downloadEpisode(series: series.id, episode) } label: { Label("Download", systemImage: "arrow.down.circle") }
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Episode \(episode.num), \(episode.title)")
    }
}

struct SeriesPoster: View {
    @EnvironmentObject var model: AppModel
    let series: Series
    let selected: Bool
    let select: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            PosterImage(url: series.cover, title: series.title)
                .overlay(alignment: .topLeading) {
                    if nowSecs() - series.lastModified < bannerNewSecs {
                        Badge(text: "NEW EP", fill: Theme.accent, color: Theme.bg).padding(phoneLayout ? 5 : 8)
                    } else if model.library.isFavSeries(series.id) {
                        Image(systemName: "star.fill").font(.system(size: phoneLayout ? 12 : 16)).foregroundStyle(Theme.accent).padding(phoneLayout ? 7 : 10)
                    }
                }
                .overlay(alignment: .topTrailing) {
                    if series.rating > 0 { Badge(text: String(format: "★ %.1f", series.rating)).padding(phoneLayout ? 5 : 8) }
                }
                .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(selected ? Theme.accent : .clear, lineWidth: 2))
            Text(series.title).font(.system(size: phoneLayout ? 13 : 14, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(1)
            Text([series.year, series.genre.split(separator: ",").first.map(String.init) ?? ""].filter { !$0.isEmpty }.joined(separator: " · "))
                .font(.system(size: phoneLayout ? 11 : 12)).foregroundStyle(Theme.muted).lineLimit(1)
        }
        .contentShape(Rectangle())
        .onTapGesture(perform: select)
        .contextMenu {
            Button { model.library.toggleFavSeries(series.id) } label: {
                Label(model.library.isFavSeries(series.id) ? "Remove from favourites" : "Add to favourites", systemImage: "star")
            }
        }
    }
}

/// Series with an unfinished episode, to carry on watching (hidden when
/// there are none). Tap one to see the series, ▶ to resume; ✕ takes one out.
struct SeriesContinueWatching: View {
    @EnvironmentObject var model: AppModel
    /// Shows a series at the top of the tab, with its episodes.
    let show: (String) -> Void

    var body: some View {
        let list = Array(model.library.continueSeries().prefix(10))
        if !list.isEmpty {
            VStack(alignment: .leading, spacing: phoneLayout ? 12 : 14) {
                SectionTitle(title: "Continue watching")
                ScrollView(.horizontal) {
                    HStack(alignment: .top, spacing: phoneLayout ? 12 : 16) {
                        ForEach(list, id: \.series) { item in
                            SeriesContinueTile(seriesID: item.series, episodeID: item.episode, progress: item.progress, show: show)
                                .frame(width: phoneLayout ? 230 : 300)
                        }
                    }
                }
                .scrollIndicators(.hidden)
            }
        }
    }
}

struct SeriesContinueTile: View {
    @EnvironmentObject var model: AppModel
    let seriesID: String
    let episodeID: String
    let progress: WatchProgress
    let show: (String) -> Void

    var body: some View {
        // Asks for the episodes now, so ▶ can play straight away.
        let info = model.seriesInfo(seriesID)
        VStack(alignment: .leading, spacing: 8) {
            ZStack {
                RemoteImage(url: progress.image, size: progress.image.contains("w1280") ? .backdrop : .poster) { Theme.placeholder(progress.title) }
                ProgressLine(fraction: progress.fraction, height: 4).frame(maxHeight: .infinity, alignment: .bottom)
            }
            .aspectRatio(16 / 9, contentMode: .fit)
            .clipShape(RoundedRectangle(cornerRadius: 10))
            .contentShape(Rectangle())
            .onTapGesture { show(seriesID) }
            // ▶ resumes the episode straight away.
            .overlay {
                Button { resume(info) } label: {
                    Image(systemName: "play.fill").font(.system(size: 18, weight: .bold)).foregroundStyle(Theme.bg)
                        .frame(width: 54, height: 54).background(Circle().fill(Theme.accent))
                }
                .buttonStyle(PressStyle())
                .accessibilityLabel("Resume")
            }
            .overlay(alignment: .topTrailing) {
                RemoveFromContinueButton { withAnimation { model.library.lastEpisode[seriesID] = nil } }
            }
            HStack {
                Text(progress.title).font(.system(size: phoneLayout ? 13 : 14, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                Spacer(minLength: 4)
                Text("\(formatMinutes(progress.dur - progress.pos)) left").font(.system(size: 12)).foregroundStyle(Theme.muted)
            }
        }
        .contentShape(Rectangle())
        .onTapGesture { show(seriesID) }
        .contextMenu {
            Button { resume(info) } label: { Label("Resume", systemImage: "play.fill") }
            Button { show(seriesID) } label: { Label("Episodes and details", systemImage: "info.circle") }
            Button(role: .destructive) { model.library.lastEpisode[seriesID] = nil } label: {
                Label("Remove from Continue watching", systemImage: "xmark")
            }
        }
    }

    /// Plays the episode once the series' episodes are known; until then the
    /// banner shows the series (its Resume button plays it).
    private func resume(_ info: SeriesInfo?) {
        if let ep = info?.episode(episodeID) {
            model.playEpisode(series: seriesID, ep)
        } else {
            show(seriesID)
        }
    }
}
