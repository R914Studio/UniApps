import SwiftUI

// The Series tab on the phone: posters (three a row) with category chips;
// tapping one opens its page with Resume, its seasons and episodes. Port of
// the Windows app's ui/series.rs, as two pages for a phone held upright.

/// "NEW EP" when the series changed this recently.
private let newEpisodeSecs = 7 * 86400

struct SeriesView: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        if model.seriesOpen, let id = model.seriesSelected, let s = model.catalog?.series(id) {
            SeriesPanel(series: s)
                .transition(.move(edge: .trailing))
        } else {
            SeriesGrid()
        }
    }
}

private struct SeriesGrid: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        let searching = !(model.search[.series] ?? "").trimmingCharacters(in: .whitespaces).isEmpty
        let items = model.seriesItems
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                SectionTitle(title: searching ? "Results" : "Series", count: items.count)
                Spacer()
                AppButton(icon: "arrow.up.arrow.down",
                          label: model.seriesSort == .added ? "Updated" : model.seriesSort.rawValue, height: 36) {
                    model.seriesSort = model.seriesSort.next
                }
                .accessibilityLabel("Sort: \(model.seriesSort == .added ? "Recently updated" : model.seriesSort.rawValue)")
            }
            if !searching {
                FilterChips(categories: model.catalog?.seriesCategories ?? [], favourites: model.library.favSeries.count,
                            selection: $model.seriesFilter)
            }
            if items.isEmpty {
                Text(model.seriesFilter == .favourites ? "No favourite series yet. Tap ☆ on a series to add it." : "No series here.")
                    .font(.system(size: 15)).foregroundStyle(Theme.muted).multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollView {
                    LazyVGrid(columns: posterColumns, spacing: 16) {
                        ForEach(items, id: \.self) { i in
                            let s = model.catalog!.series[i]
                            SeriesPoster(series: s, selected: s.id == model.seriesSelected)
                        }
                    }
                    .padding(.bottom, 20)
                }
                .scrollIndicators(.hidden)
                .scrollDismissesKeyboard(.immediately)
                .refreshable { model.reload(force: true) }
            }
        }
    }
}

struct SeriesPoster: View {
    @EnvironmentObject var model: AppModel
    let series: Series
    let selected: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            PosterImage(url: series.cover, title: series.title)
                .overlay(alignment: .topLeading) {
                    if nowSecs() - series.lastModified < newEpisodeSecs {
                        Badge(text: "NEW EP", fill: Theme.accent, color: Theme.bg).padding(5)
                    } else if model.library.isFavSeries(series.id) {
                        Image(systemName: "star.fill").font(.system(size: 12)).foregroundStyle(Theme.accent).padding(7)
                    }
                }
                .overlay(alignment: .topTrailing) {
                    if series.rating > 0 { Badge(text: String(format: "★ %.1f", series.rating)).padding(5) }
                }
                .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(selected ? Theme.accent : .clear, lineWidth: 2))
            Text(series.title).font(.system(size: 13, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(1)
            Text([series.year, series.genre.split(separator: ",").first.map(String.init) ?? ""].filter { !$0.isEmpty }.joined(separator: " · "))
                .font(.system(size: 11)).foregroundStyle(Theme.muted).lineLimit(1)
        }
        .contentShape(Rectangle())
        .onTapGesture {
            if model.seriesSelected != series.id { model.seriesSeason = nil }
            model.seriesSelected = series.id
            withAnimation(.easeOut(duration: 0.2)) { model.seriesOpen = true }
        }
        .contextMenu {
            Button { model.library.toggleFavSeries(series.id) } label: {
                Label(model.library.isFavSeries(series.id) ? "Remove from favourites" : "Add to favourites", systemImage: "star")
            }
        }
    }
}

struct SeriesPanel: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer
    let series: Series

    /// What Resume plays: the last episode if unfinished, else the one
    /// after it, else the first. With its label.
    private func resumeTarget(_ info: SeriesInfo) -> (Episode, String)? {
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

    var body: some View {
        let info = model.seriesInfo(series.id)
        let target = info.flatMap(resumeTarget)
        let playing: Bool = { if case .episode(let sid, _)? = model.now?.media { return sid == series.id && player.isPlaying }; return false }()
        ScrollView {
        VStack(alignment: .leading, spacing: 12) {
            AppButton(icon: "chevron.left", label: "Series", height: 38) {
                withAnimation(.easeOut(duration: 0.2)) { model.seriesOpen = false }
            }
            .accessibilityLabel("Back to all series")
            if playing {
                MiniPlayer(radius: 12).aspectRatio(16 / 9, contentMode: .fit)
                Text(series.title).font(.system(size: 21, weight: .bold)).foregroundStyle(Theme.text).lineLimit(2)
                if let now = model.now {
                    Text("Now playing · \(now.title.components(separatedBy: " · ").last ?? "") · \(now.subtitle)")
                        .font(.system(size: 13)).foregroundStyle(Theme.accent).lineLimit(1)
                }
            } else {
                Color.clear.aspectRatio(16 / 9, contentMode: .fit)
                    .overlay {
                        RemoteImage(url: series.backdrop.isEmpty ? series.cover : series.backdrop,
                                    size: series.backdrop.isEmpty ? .poster : .backdrop) { Theme.placeholder(series.title) }
                    }
                    .overlay(alignment: .bottomLeading) {
                        ZStack(alignment: .bottomLeading) {
                            LinearGradient(colors: [.clear, .black.opacity(0.85)], startPoint: .top, endPoint: .bottom)
                            Text(series.title).font(.system(size: 26, weight: .bold)).foregroundStyle(.white).lineLimit(2).padding(16)
                        }
                    }
                    .clipShape(RoundedRectangle(cornerRadius: 12))
            }
            HStack(spacing: 12) {
                if !series.year.isEmpty { Text(series.year) }
                if let g = series.genre.split(separator: ",").first { Text(g.trimmingCharacters(in: .whitespaces)) }
                if let info { Text(info.seasons.count == 1 ? "1 season" : "\(info.seasons.count) seasons") }
                if series.rating > 0 { Text(String(format: "★ %.1f", series.rating)) }
            }
            .font(.system(size: 13)).foregroundStyle(Theme.muted)
            Text(series.plot).font(.system(size: 14)).foregroundStyle(Theme.text.opacity(0.85)).lineLimit(3)
            HStack(spacing: 10) {
                AccentButton(label: target?.1 ?? (info == nil ? "Loading episodes…" : "No episodes"), enabled: target != nil) {
                    if let t = target { model.playEpisode(series: series.id, t.0) }
                }
                if !series.trailer.isEmpty {
                    AppButton(kind: .soft, icon: "film", height: 48) { openTrailer(series.trailer) }.accessibilityLabel("Trailer")
                }
                StarButton(on: model.library.isFavSeries(series.id), size: 48) { model.library.toggleFavSeries(series.id) }
                    .background(RoundedRectangle(cornerRadius: 10).fill(Theme.raised))
            }
            Rectangle().fill(Theme.line).frame(height: 1)
            if let info, !info.seasons.isEmpty {
                let season = model.seriesSeason.flatMap { n in info.seasons.contains { $0.0 == n } ? n : nil }
                    ?? target?.0.season ?? info.seasons[0].0
                ScrollView(.horizontal) {
                    HStack(spacing: 8) {
                        ForEach(info.seasons.map(\.0), id: \.self) { n in
                            Chip(label: n == 0 ? "Specials" : "Season \(n)", on: n == season) { model.seriesSeason = n }
                        }
                    }
                }
                .scrollIndicators(.hidden)
                let episodes = info.seasons.first { $0.0 == season }?.1 ?? []
                LazyVStack(spacing: 2) {
                    ForEach(episodes) { ep in
                        EpisodeRow(series: series, episode: ep, current: ep.id == target?.0.id)
                    }
                }
            } else if info == nil {
                ProgressView().frame(maxWidth: .infinity).padding(.top, 20)
            }
        }
        .padding(.bottom, 20)
        }
        .scrollIndicators(.hidden)
    }
}

struct EpisodeRow: View {
    @EnvironmentObject var model: AppModel
    let series: Series
    let episode: Episode
    let current: Bool

    var body: some View {
        let progress = model.library.progress[episodeKey(episode.id)]
        HStack(spacing: 12) {
            ZStack {
                RemoteImage(url: episode.image, size: .poster) { Theme.placeholder(series.title) }
                if episode.image.isEmpty || current {
                    Color.black.opacity(episode.image.isEmpty ? 0 : 0.45)
                    Text("E\(episode.num)").font(.system(size: 14, weight: .bold)).foregroundStyle(.white)
                }
            }
            .frame(width: 72, height: 42)
            .clipShape(RoundedRectangle(cornerRadius: 8))
            VStack(alignment: .leading, spacing: 5) {
                Text(episode.title).font(.system(size: 14, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                HStack(spacing: 10) {
                    if episode.durationSecs > 0 {
                        Text(formatMinutes(Double(episode.durationSecs))).font(.system(size: 12)).foregroundStyle(Theme.muted)
                    }
                    ProgressLine(fraction: progress.map { $0.finished ? 1 : $0.fraction } ?? 0)
                }
            }
            DownloadButton(id: episodeKey(episode.id)) { model.downloadEpisode(series: series.id, episode) }
            Image(systemName: "play.fill").font(.system(size: 12)).foregroundStyle(current ? Theme.accent : Theme.muted).frame(width: 22)
        }
        .padding(.vertical, 6)
        .padding(.horizontal, 6)
        .background(RoundedRectangle(cornerRadius: 10).fill(current ? Theme.accentSoft : .clear))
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
    }
}
