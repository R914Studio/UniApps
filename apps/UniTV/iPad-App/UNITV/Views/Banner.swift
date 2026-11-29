import SwiftUI

// The sliding banners at the top of Movies and Series (a few titles, one at
// a time: swipe sideways or tap the dots), and the search bar that opens
// from the header's search button. The same file is in the iPad and iPhone
// apps; only `phoneLayout` differs.

/// The iPhone lays banners out upright (picture over the details); the iPad
/// side by side.
let phoneLayout = false

/// Height of a banner page.
var bannerHeight: CGFloat {
    phoneLayout ? (UIScreen.main.bounds.width - 2 * 14) * 9 / 16 + 286 : 360
}

/// Posters in the Series grid.
let seriesColumns = [GridItem(.adaptive(minimum: 150, maximum: 200), spacing: 16)]

/// Width of an episode card (Series, under the banner).
let episodeCardWidth: CGFloat = phoneLayout ? 210 : 250

/// Pages that slide sideways, with dots under them to show and pick the page.
struct BannerPager<Content: View>: View {
    let count: Int
    @Binding var page: Int
    let height: CGFloat
    @ViewBuilder let content: (Int) -> Content

    var body: some View {
        let current = Binding(get: { min(max(page, 0), max(count - 1, 0)) }, set: { page = $0 })
        VStack(spacing: 6) {
            TabView(selection: current) {
                ForEach(0..<count, id: \.self) { i in
                    content(i).tag(i)
                }
            }
            .tabViewStyle(.page(indexDisplayMode: .never))
            .frame(height: height)
            if count > 1 { PageDots(count: count, page: current) }
        }
        .sensoryFeedback(.selection, trigger: page)
    }
}

/// One dot per page; the current one is a longer green bar. Tap a dot to go there.
struct PageDots: View {
    let count: Int
    @Binding var page: Int

    var body: some View {
        HStack(spacing: 0) {
            ForEach(0..<count, id: \.self) { i in
                Button {
                    withAnimation(.easeInOut(duration: 0.3)) { page = i }
                } label: {
                    Capsule()
                        .fill(i == page ? Theme.accent : Theme.lineStronger)
                        .frame(width: i == page ? 22 : 8, height: 8)
                        .padding(.horizontal, 4)
                        .frame(height: 30)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Page \(i + 1) of \(count)")
            }
        }
        .frame(maxWidth: .infinity)
        .animation(.easeOut(duration: 0.2), value: page)
    }
}

/// The Movies banner: the picked movie, then those new this week.
struct MovieBanner: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        let items = model.movieBannerItems
        if let cat = model.catalog, !items.isEmpty {
            BannerPager(count: items.count, page: $model.movieBanner, height: bannerHeight) { i in
                MovieHero(movie: cat.movies[items[i]])
            }
        }
    }
}

/// The Series banner: the picked series, then those with new episodes.
struct SeriesBanner: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        let items = model.seriesBannerItems
        if let cat = model.catalog, !items.isEmpty {
            BannerPager(count: items.count, page: $model.seriesBanner, height: bannerHeight) { i in
                SeriesHero(series: cat.series[items[i]])
            }
        }
    }
}

// MARK: - Search

extension AppModel {
    /// What the search bar says while empty.
    var searchHint: String {
        guard let c = catalog else { return "Search" }
        switch tab {
        case .quick: return "Search quick access"
        case .live: return "Search \(group(c.live.count)) channels"
        case .movies: return "Search \(group(c.movies.count)) movies"
        case .series: return "Search \(group(c.series.count)) series"
        case .downloads: return "Search downloads"
        }
    }

    /// Whether the current tab is being searched.
    var isSearching: Bool { !(search[tab] ?? "").trimmingCharacters(in: .whitespaces).isEmpty }

    /// Closes the search bar and clears what was searched.
    func closeSearch() {
        search[tab] = ""
        searchOpen = false
    }
}

/// The header's search button: opens the search bar.
struct SearchButton: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        AppButton(kind: model.searchOpen || model.isSearching ? .soft : (phoneLayout ? .ghost : .outline), icon: "magnifyingglass") {
            withAnimation(.easeOut(duration: 0.2)) {
                if model.searchOpen { model.closeSearch() } else { model.searchOpen = true }
            }
        }
        .accessibilityLabel("Search")
    }
}

/// The search bar under the header: wide, with the keyboard up straight
/// away, so what's typed is easy to see. Cancel closes it.
struct SearchBar: View {
    @EnvironmentObject var model: AppModel
    @FocusState private var focused: Bool

    var body: some View {
        let text = Binding(get: { model.search[model.tab] ?? "" }, set: {
            model.search[model.tab] = $0
            model.playerPage = false
        })
        HStack(spacing: 10) {
            HStack(spacing: 10) {
                Image(systemName: "magnifyingglass").foregroundStyle(Theme.accent)
                TextField(model.searchHint, text: text)
                    .focused($focused)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .submitLabel(.search)
                    .onSubmit { focused = false }
                    .font(.system(size: 17))
                    .foregroundStyle(Theme.text)
                if !text.wrappedValue.isEmpty {
                    Button { text.wrappedValue = "" } label: {
                        Image(systemName: "xmark.circle.fill").foregroundStyle(Theme.muted).frame(width: 36, height: 36)
                    }
                    .accessibilityLabel("Clear search")
                }
            }
            .padding(.horizontal, 14)
            .frame(height: 48)
            .background(RoundedRectangle(cornerRadius: 12).fill(Theme.surface))
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Theme.accent.opacity(0.7), lineWidth: 1.5))
            Button("Cancel") {
                withAnimation(.easeOut(duration: 0.2)) { model.closeSearch() }
            }
            .font(.system(size: 16, weight: .semibold))
            .foregroundStyle(Theme.accent)
        }
        .onAppear { focused = true }
        .onChange(of: model.tab) { _, _ in focused = true }
    }
}

/// The ✕ in the corner of a Continue watching tile.
struct RemoveFromContinueButton: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "xmark").font(.system(size: 11, weight: .bold)).foregroundStyle(.white)
                .frame(width: 26, height: 26)
                .background(Circle().fill(.black.opacity(0.75)))
                .frame(width: 40, height: 40)
                .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .padding(2)
        .accessibilityLabel("Remove from Continue watching")
    }
}
