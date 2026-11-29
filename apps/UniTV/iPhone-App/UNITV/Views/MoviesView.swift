import SwiftUI

// The Movies tab on the phone: a sliding banner with the picked movie and
// those new this week, picture on top and details under it, Continue watching scrolling
// sideways, then all movies as posters (three a row) with category chips and
// sorting. Port of the Windows app's ui/movies.rs.

/// Shown as "New this week" when added this recently.
private let newSecs = 7 * 86400

struct MoviesView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer

    var body: some View {
        let searching = !(model.search[.movies] ?? "").trimmingCharacters(in: .whitespaces).isEmpty
        let items = model.movieItems
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    if !searching {
                        // The picked movie and those new this week; swipe to see the next.
                        MovieBanner().id("top")
                    }
                    if !searching { ContinueWatching() }
                    HStack {
                        SectionTitle(title: searching ? "Results" : "All movies", count: items.count)
                        Spacer()
                        AppButton(icon: "arrow.up.arrow.down", label: model.movieSort.rawValue, height: 36) {
                            model.movieSort = model.movieSort.next
                        }
                        .accessibilityLabel("Sort: \(model.movieSort.rawValue)")
                    }
                    if !searching {
                        FilterChips(categories: model.catalog?.movieCategories ?? [], favourites: model.library.favMovies.count,
                                    selection: $model.movieFilter)
                    }
                    if items.isEmpty {
                        Text(model.movieFilter == .favourites ? "No favourite movies yet. Tap ☆ on a movie to add it." : "No movies here.")
                            .font(.system(size: 16)).foregroundStyle(Theme.muted).frame(maxWidth: .infinity, minHeight: 120)
                    } else {
                        LazyVGrid(columns: posterColumns, spacing: 16) {
                            ForEach(items, id: \.self) { i in
                                MoviePoster(movie: model.catalog!.movies[i]) {
                                    // Picked from the search results: close the search so the banner shows it.
                                    if searching { model.closeSearch() }
                                    model.movieSelected = model.catalog!.movies[i].id
                                    DispatchQueue.main.async { withAnimation { proxy.scrollTo("top", anchor: .top) } }
                                }
                            }
                        }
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

/// Three posters a row on a phone (more on a big one).
let posterColumns = [GridItem(.adaptive(minimum: 104, maximum: 160), spacing: 10)]

struct MovieHero: View {
    @EnvironmentObject var model: AppModel
    let movie: Movie

    var body: some View {
        let info = model.vodInfo(movie.id)
        let progress = model.library.progress[movieKey(movie.id)].flatMap { $0.resumable ? $0 : nil }
        let trailer = (info?.trailer).flatMap { $0.isEmpty ? nil : $0 } ?? (movie.trailer.isEmpty ? nil : movie.trailer)
        VStack(alignment: .leading, spacing: 0) {
            Color.clear
                .aspectRatio(16 / 9, contentMode: .fit)
                .overlay {
                    RemoteImage(url: (info?.backdrop).flatMap { $0.isEmpty ? nil : $0 } ?? movie.poster,
                                size: info?.backdrop.isEmpty == false ? .backdrop : .poster) {
                        Theme.placeholder(movie.title)
                    }
                }
                .clipped()
                .overlay(alignment: .bottom) {
                    LinearGradient(colors: [.clear, Color(hex: 0x18141C)], startPoint: .top, endPoint: .bottom).frame(height: 70)
                }
                .overlay(alignment: .topLeading) {
                    if nowSecs() - movie.added < newSecs {
                        Badge(text: "New this week", fill: Theme.accentSoft, color: Theme.accent).padding(10)
                    }
                }
            VStack(alignment: .leading, spacing: 8) {
                Text(movie.title).font(.system(size: 24, weight: .bold)).foregroundStyle(Theme.text).lineLimit(2)
                    .minimumScaleFactor(0.7)
                HStack(spacing: 10) {
                    ForEach(meta(info), id: \.self) { Text($0).lineLimit(1) }
                    if movie.is4K {
                        Text("4K").font(.system(size: 10, weight: .bold)).padding(.horizontal, 5).padding(.vertical, 2)
                            .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(Theme.muted))
                    }
                }
                .font(.system(size: 12)).foregroundStyle(Theme.muted)
                Text(info?.plot ?? (model.demo ? "A lone engineer on a failing relay station picks up a signal from home that should not exist." : "Loading details…"))
                    .font(.system(size: 14)).foregroundStyle(Theme.text.opacity(0.85)).lineLimit(3)
                if let cast = info?.cast, !cast.isEmpty {
                    Text("With \(cast)").font(.system(size: 12)).foregroundStyle(Theme.muted).lineLimit(1)
                }
                Spacer(minLength: 0)
                HStack(spacing: 8) {
                    AccentButton(label: progress != nil ? "Resume" : "Play", height: 46) {
                        model.playMovie(movie.id)
                    }
                    if progress != nil {
                        AppButton(kind: .soft, icon: "backward.end.fill", height: 46) { model.playMovie(movie.id, fromStart: true) }
                            .accessibilityLabel("Play from the start")
                    }
                    if let trailer {
                        AppButton(kind: .soft, icon: "film", height: 46) { openTrailer(trailer) }.accessibilityLabel("Trailer")
                    }
                    DownloadButton(id: movieKey(movie.id), boxed: true, height: 46) { model.downloadMovie(movie.id) }
                    StarButton(on: model.library.isFavMovie(movie.id), size: 46) { model.library.toggleFavMovie(movie.id) }
                        .background(RoundedRectangle(cornerRadius: 10).fill(Theme.raised))
                }
                .padding(.top, 4)
            }
            .padding(14)
            .frame(maxHeight: .infinity, alignment: .top)
        }
        .frame(maxHeight: .infinity, alignment: .top)
        .background(Color(hex: 0x18141C))
        .clipShape(RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(Theme.line))
    }

    private func meta(_ info: VodInfo?) -> [String] {
        var out: [String] = []
        if !movie.year.isEmpty { out.append(movie.year) }
        if let g = info?.genre, !g.isEmpty { out.append(g.replacingOccurrences(of: ", ", with: " · ")) }
        else { out.append(model.catalog?.movieCategory(movie.categoryID) ?? "") }
        if let d = info?.durationSecs, d > 0 { out.append(formatMinutes(Double(d)).replacingOccurrences(of: " min", with: "m")) }
        if movie.rating > 0 { out.append(String(format: "★ %.1f", movie.rating)) }
        return out.filter { !$0.isEmpty }
    }
}

/// Movies started and not finished; the one playing comes first and plays
/// in its tile.
struct ContinueWatching: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer

    var body: some View {
        let playing: String? = { if case .movie(let id)? = model.now?.media, player.isPlaying { return id }; return nil }()
        var list = model.library.continueMovies().filter { $0.0 != playing }
        if let id = playing, let now = model.now {
            list.insert((id, model.library.progress[movieKey(id)] ?? WatchProgress(pos: 0, dur: 0, at: 0, title: now.title)), at: 0)
        }
        let shown = Array(list.prefix(10))
        return Group {
            if !shown.isEmpty {
                VStack(alignment: .leading, spacing: 12) {
                    SectionTitle(title: "Continue watching")
                    ScrollView(.horizontal) {
                        HStack(alignment: .top, spacing: 12) {
                            ForEach(shown, id: \.0) { id, p in
                                tile(id, p, playing: id == playing).frame(width: 230)
                            }
                        }
                    }
                    .scrollIndicators(.hidden)
                }
            }
        }
    }

    private func tile(_ id: String, _ p: WatchProgress, playing: Bool) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Group {
                if playing {
                    MiniPlayer()
                } else {
                    ZStack {
                        RemoteImage(url: p.image, size: p.image.contains("w1280") ? .backdrop : .poster) { Theme.placeholder(p.title) }
                        Image(systemName: "play.fill").font(.system(size: 16, weight: .bold)).foregroundStyle(.white)
                            .frame(width: 48, height: 48).background(Circle().fill(.black.opacity(0.85)))
                        ProgressLine(fraction: p.fraction, height: 4).frame(maxHeight: .infinity, alignment: .bottom)
                    }
                    .clipShape(RoundedRectangle(cornerRadius: 10))
                    .contentShape(Rectangle())
                    .onTapGesture { model.playMovie(id) }
                    .overlay(alignment: .topTrailing) {
                        RemoveFromContinueButton { withAnimation { model.library.progress[movieKey(id)] = nil } }
                    }
                    .contextMenu {
                        Button { model.playMovie(id) } label: { Label("Resume", systemImage: "play.fill") }
                        Button { model.playMovie(id, fromStart: true) } label: { Label("Play from the start", systemImage: "backward.end") }
                        Button { model.movieSelected = id } label: { Label("Details", systemImage: "info.circle") }
                        Button(role: .destructive) { model.library.progress[movieKey(id)] = nil } label: {
                            Label("Remove from Continue watching", systemImage: "xmark")
                        }
                    }
                }
            }
            .aspectRatio(16 / 9, contentMode: .fit)
            HStack {
                Text(p.title).font(.system(size: 13, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                Spacer(minLength: 4)
                if playing, let tl = player.timeline {
                    Text("\(tl.paused ? "Paused" : "Playing") · \(formatMinutes(tl.end - tl.pos)) left")
                        .font(.system(size: 12)).foregroundStyle(Theme.accent)
                } else if !playing {
                    Text("\(formatMinutes(p.dur - p.pos)) left").font(.system(size: 12)).foregroundStyle(Theme.muted)
                }
            }
        }
        .frame(maxWidth: .infinity)
    }
}

struct MoviePoster: View {
    @EnvironmentObject var model: AppModel
    let movie: Movie
    let select: () -> Void

    var body: some View {
        let selected = model.movieSelected == movie.id
        let progress = model.library.progress[movieKey(movie.id)]
        VStack(alignment: .leading, spacing: 6) {
            PosterImage(url: movie.poster, title: movie.title)
                .overlay(alignment: .topTrailing) {
                    if movie.rating > 0 { Badge(text: String(format: "★ %.1f", movie.rating)).padding(5) }
                }
                .overlay(alignment: .topLeading) {
                    if model.library.isFavMovie(movie.id) {
                        Image(systemName: "star.fill").font(.system(size: 12)).foregroundStyle(Theme.accent).padding(7)
                    }
                }
                .overlay(alignment: .bottom) {
                    if let p = progress, p.pos > 0 { ProgressLine(fraction: p.fraction).padding(6) }
                }
                .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(selected ? Theme.accent : .clear, lineWidth: 2))
            Text(movie.title).font(.system(size: 13, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(1)
            Text([movie.year, model.catalog?.movieCategory(movie.categoryID) ?? ""].filter { !$0.isEmpty }.joined(separator: " · "))
                .font(.system(size: 11)).foregroundStyle(Theme.muted).lineLimit(1)
        }
        .contentShape(Rectangle())
        .onTapGesture(count: 2) { model.playMovie(movie.id) }
        .onTapGesture(perform: select)
        .contextMenu {
            Button { model.playMovie(movie.id) } label: { Label("Play", systemImage: "play.fill") }
            if model.downloads.item(movieKey(movie.id)) == nil {
                Button { model.downloadMovie(movie.id) } label: { Label("Download", systemImage: "arrow.down.circle") }
            }
            Button { model.library.toggleFavMovie(movie.id) } label: {
                Label(model.library.isFavMovie(movie.id) ? "Remove from favourites" : "Add to favourites", systemImage: "star")
            }
        }
    }
}

/// A 2:3 poster, or a tinted placeholder with the title while it loads.
struct PosterImage: View {
    let url: String
    let title: String

    var body: some View {
        Color.clear
            .aspectRatio(2 / 3, contentMode: .fit)
            .overlay {
                RemoteImage(url: url, size: .poster) {
                    ZStack(alignment: .bottomLeading) {
                        Theme.placeholder(title)
                        Text(title).font(.system(size: 13, weight: .bold)).foregroundStyle(Theme.text).lineLimit(3).padding(8)
                    }
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 10))
    }
}

/// "All", "Favourites" and the categories, scrolling sideways.
struct FilterChips: View {
    let categories: [Category]
    let favourites: Int
    @Binding var selection: Filter

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 8) {
                Chip(label: "All", on: selection == .all) { selection = .all }
                if favourites > 0 {
                    Chip(label: "★ Favourites (\(favourites))", on: selection == .favourites) { selection = .favourites }
                }
                ForEach(categories.filter { $0.count > 0 }) { c in
                    Chip(label: c.name, on: selection == .category(c.id)) { selection = .category(c.id) }
                }
            }
            .padding(.vertical, 2)
        }
        .scrollIndicators(.hidden)
    }
}

/// Opens a YouTube trailer (a video id or a full link).
func openTrailer(_ code: String) {
    let link = code.hasPrefix("http") ? code : "https://www.youtube.com/watch?v=\(code)"
    if let url = URL(string: link) { UIApplication.shared.open(url) }
}
