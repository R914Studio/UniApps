import Foundation

/// Made-up lists for screenshots on the cloud Mac (launched with
/// -UNITVDemo), named like the design mockups. Never used otherwise.
enum DemoData {
    static func catalog() -> Catalog {
        var cat = Catalog()
        let groups = ["Arabic", "Sports", "News", "Entertainment", "Documentary", "Kids", "United Kingdom", "United States"]
        cat.liveCategories = groups.enumerated().map { Category(id: "\($0.offset + 1)", name: $0.element) }
        let channels: [(String, Int)] = [
            ("F: THAMANYA 1 SPORT ᴴᴰ", 2), ("F: THAMANYA 2 SPORT ᴴᴰ", 2), ("◉: AL-KASS 4 ᴴᴰ", 2), ("◉: AL-KASS 5 ᴴᴰ", 2),
            ("◉: AL-KASS 6 ᴴᴰ", 2), ("AR: Rotana Khalijeah ᴴᴰ", 1), ("AR: MBC 1 ᴴᴰ", 1), ("US: A&E ᴴᴰ", 8),
            ("US: CRIME & INVESTIGATION ᴴᴰ", 8), ("US: OXYGEN ᴴᴰ", 8), ("UK: ID +1", 7), ("AR: AL EKHBARIYA SY ᴴᴰ", 3),
            ("AR: Al Jazeera ᴴᴰ", 3), ("AR: DW English", 3), ("AR: DW Arabic ᴴᴰ", 3), ("F: ALWAN SPORT 1 ᴴᴰ", 2),
            ("F: ALWAN SPORT 2 ᴴᴰ", 2), ("BE: AL-KASS 1 ᴴᴰ", 2), ("BE: AL-KASS 2 ᴴᴰ", 2), ("BE: AL-KASS 3 ᴴᴰ", 2),
            ("SPO: STC 1 ᴿᴬᵂ", 2), ("STC: STC TV SPORTS 1 ᴴᴰ", 2), ("F: ALWAN SPORT 3 ᴿᴬᵂ", 2), ("GOBX: STC 3 ᴴᴰ", 2),
            ("AR: MBC 2 ᴴᴰ", 1), ("AR: MBC Drama ᴴᴰ", 1), ("UK: BBC One ᴴᴰ", 7), ("UK: Sky News ᴴᴰ", 3),
            ("US: Cartoon Network", 6), ("US: Discovery ᴴᴰ", 5), ("US: National Geographic ᴴᴰ", 5), ("AR: Spacetoon", 6),
        ]
        cat.live = channels.enumerated().map { i, c in
            let (title, quality) = channelTitle(c.0)
            return LiveStream(id: "\(100 + i)", num: i + 1, name: c.0, title: title, quality: quality, nameLC: c.0.lowercased(),
                              categoryID: "\(c.1)", icon: "", epgID: "demo\(i % 12)", archiveDays: i % 5 == 0 ? 3 : 0,
                              added: 1_700_000_000 + i)
        }
        let movieGroups = ["Action", "Comedy", "Drama", "Thriller", "Sci-fi", "Fantasy", "Horror", "Family"]
        cat.movieCategories = movieGroups.enumerated().map { Category(id: "m\($0.offset)", name: $0.element) }
        let movies: [(String, String, Int, Double)] = [
            ("The Quiet Orbit", "2025", 4, 8.1), ("Salt & Ember", "2025", 2, 7.8), ("Northbound", "2024", 3, 7.1),
            ("Glass Kingdom", "2025", 5, 6.9), ("Night Market", "2023", 1, 7.4), ("Last Light in Aden", "2024", 2, 8.2),
            ("Iron Tide", "2025", 0, 6.6), ("The Cartographer", "2022", 3, 7.6), ("Desert Static", "2025", 4, 7.0),
            ("Little Comet", "2024", 7, 7.3), ("Ninety Seconds", "2023", 0, 6.8), ("Paper Lanterns", "2025", 1, 7.2),
            ("Hollow Signal", "2024", 6, 6.4), ("Blue Hour", "2023", 2, 7.5), ("The Long Road", "2022", 2, 6.9),
            ("Saffron Sky", "2025", 1, 7.7), ("Red Harbour", "2024", 0, 6.5), ("Midnight Ferry", "2023", 3, 7.0),
        ]
        cat.movies = movies.enumerated().map { i, m in
            Movie(id: "\(500 + i)", title: m.0, year: m.1, nameLC: m.0.lowercased(), categoryID: "m\(m.2)", poster: "",
                  rating: m.3, added: Int(Date().timeIntervalSince1970) - i * 86400, ext: "mp4", is4K: i == 0, trailer: i == 0 ? "x" : "")
        }
        cat.seriesCategories = ["Arabic", "Turkish", "English", "Kids"].enumerated().map { Category(id: "s\($0.offset)", name: $0.element) }
        let series: [(String, String, String, Int)] = [
            ("House of Dunes", "2024", "Drama", 0), ("Harbour Lights", "2023", "Mystery", 2), ("The Fourth Floor", "2025", "Comedy", 2),
            ("Kingdom of Sand", "2022", "Historical", 0), ("Signal Lost", "2025", "Sci-fi", 2), ("Neighbours of Jasmine St.", "2021", "Family", 0),
            ("Cold Case Riyadh", "2024", "Crime", 0), ("Brothers in Arms", "2023", "Action", 1), ("Moonlit Souq", "2025", "Romance", 0),
            ("The Long Shift", "2024", "Medical", 2), ("Pixel Pals", "2023", "Kids", 3), ("Afterhours", "2025", "Thriller", 1),
        ]
        let now = Int(Date().timeIntervalSince1970)
        cat.series = series.enumerated().map { i, s in
            Series(id: "\(900 + i)", title: s.0, year: s.1, nameLC: s.0.lowercased(), categoryID: "s\(s.3)", cover: "", backdrop: "",
                   plot: "[Series synopsis from the provider]", genre: s.2, rating: 7 + Double(i % 4) * 0.4,
                   lastModified: now - (i % 3 == 0 ? 86400 : 30 * 86400), trailer: "")
        }
        cat.index()
        cat.summary = "\(cat.live.count) channels · \(cat.movies.count) movies · \(cat.series.count) series · demo"
        return cat
    }

    static func quickChannels(_ cat: Catalog) -> [Channel] {
        cat.live.prefix(24).map { Channel(name: $0.name, streamID: $0.id) }
    }

    static func guide() -> Guide {
        let titles = ["Saudi League: Al Hilal v Al Nassr", "Basketball Live", "Qatar Stars League", "Evening Drama",
                      "Classic Gulf Comedy", "True Crime Files", "Snapped", "News Bulletin", "Newshour", "DW News",
                      "Murder Comes to Town", "Tennis: Quarter-final"]
        let now = Int(Date().timeIntervalSince1970)
        let hour = now - now % 1800 - 1800
        var g = Guide()
        for (i, title) in titles.enumerated() {
            var list: [Programme] = []
            var t = hour - (i % 3) * 900
            for k in 0..<14 {
                let len = [30, 60, 45, 90][(i + k) % 4] * 60
                list.append(Programme(start: t, stop: t + len, title: k == 0 ? title : "\(titles[(i + k) % titles.count])",
                                      desc: "", startServer: ""))
                t += len
            }
            g.byChannel["demo\(i)"] = list
        }
        return g
    }

    static func downloads(_ cat: Catalog) -> [DownloadItem] {
        var out: [DownloadItem] = []
        for (i, m) in cat.movies.prefix(3).enumerated() {
            var item = DownloadItem(id: movieKey(m.id), kind: .movie, mediaID: m.id, title: m.title,
                                    subtitle: "\(m.year) · \(cat.movieCategory(m.categoryID))", image: "", durationSecs: 6500,
                                    remoteURL: "http://demo/\(m.id).mp4", fileName: "movie-\(m.id).mp4")
            item.state = i == 0 ? .downloading : .done
            item.total = Int64([2_400_000_000, 1_800_000_000, 3_100_000_000][i])
            item.received = i == 0 ? item.total * 58 / 100 : item.total
            out.append(item)
        }
        let s = cat.series[0]
        for (i, name) in ["The Return", "Old Debts", "Crossroads"].enumerated() {
            var item = DownloadItem(id: episodeKey("1-\(i)"), kind: .episode, mediaID: "1-\(i)", title: name, subtitle: name,
                                    image: "", seriesID: s.id, seriesTitle: s.title, season: 1, episode: i + 1, durationSecs: 2600,
                                    remoteURL: "http://demo/e\(i).mkv", fileName: "episode-\(i).mkv")
            item.state = [.done, .paused, .failed][i]
            item.error = i == 2 ? "The server answered 403." : ""
            item.total = 610_000_000
            item.received = [item.total, item.total / 3, 0][i]
            out.append(item)
        }
        return out
    }

    static func seriesInfo() -> SeriesInfo {
        let names = ["The Return", "Old Debts", "Crossroads", "Under the Same Roof", "What the Wind Knows", "Before Dawn"]
        return SeriesInfo(seasons: (1...3).map { season in
            (season, names.enumerated().map { i, n in
                Episode(id: "\(season)-\(i)", season: season, num: i + 1, title: n, ext: "mp4",
                        durationSecs: [42, 45, 48][i % 3] * 60, plot: "", image: "")
            })
        })
    }
}
