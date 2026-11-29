package com.r914studio.unitv

// Made-up lists for trying the app on an emulator without an IPTV account
// (adb: am start -n <app>/com.r914studio.unitv.MainActivity --ez demo true
// [--es screen movies|series|search]). Nothing is saved. Port of the iPad
// app's DemoData.swift.

object Demo {
    fun catalog(): Catalog {
        val now = nowSecs()
        val groups = listOf("Arabic", "Sports", "News", "Entertainment", "Documentary", "Kids", "United Kingdom", "United States")
        val channels = listOf(
            "F: THAMANYA 1 SPORT ᴴᴰ" to 2, "F: THAMANYA 2 SPORT ᴴᴰ" to 2, "◉: AL-KASS 4 ᴴᴰ" to 2, "AR: Rotana Khalijeah ᴴᴰ" to 1,
            "AR: MBC 1 ᴴᴰ" to 1, "US: A&E ᴴᴰ" to 8, "UK: ID +1" to 7, "AR: Al Jazeera ᴴᴰ" to 3, "AR: DW Arabic ᴴᴰ" to 3,
            "AR: MBC 2 ᴴᴰ" to 1, "UK: BBC One ᴴᴰ" to 7, "US: Cartoon Network" to 6, "US: National Geographic ᴴᴰ" to 5,
        )
        val live = channels.mapIndexed { i, (name, cat) ->
            val title = name.substringAfter(": ").replace(" ᴴᴰ", "")
            LiveStream("${100 + i}", i + 1, name, title, if ("ᴴᴰ" in name) "HD" else "", name.lowercase(), "$cat", "", "demo${i % 12}", if (i % 5 == 0) 3 else 0, 1_700_000_000L + i)
        }
        val movieGroups = listOf("Action", "Comedy", "Drama", "Thriller", "Sci-fi", "Fantasy", "Horror", "Family")
        val movies = listOf(
            Triple("The Quiet Orbit", "2025", 4), Triple("Salt & Ember", "2025", 2), Triple("Northbound", "2024", 3),
            Triple("Glass Kingdom", "2025", 5), Triple("Night Market", "2023", 1), Triple("Last Light in Aden", "2024", 2),
            Triple("Iron Tide", "2025", 0), Triple("The Cartographer", "2022", 3), Triple("Desert Static", "2025", 4),
            Triple("Little Comet", "2024", 7), Triple("Ninety Seconds", "2023", 0), Triple("Paper Lanterns", "2025", 1),
            Triple("Hollow Signal", "2024", 6), Triple("Blue Hour", "2023", 2), Triple("The Long Road", "2022", 2),
            Triple("Saffron Sky", "2025", 1), Triple("Red Harbour", "2024", 0), Triple("Midnight Ferry", "2023", 3),
        ).mapIndexed { i, (title, year, cat) ->
            Movie("${500 + i}", title, year, title.lowercase(), "m$cat", "", 6.5 + (i % 5) * 0.4, now - i * 86400L, "mp4", i == 0, if (i == 0) "x" else "")
        }
        val series = listOf(
            Triple("House of Dunes", "2024", "Drama"), Triple("Harbour Lights", "2023", "Mystery"), Triple("The Fourth Floor", "2025", "Comedy"),
            Triple("Kingdom of Sand", "2022", "Historical"), Triple("Signal Lost", "2025", "Sci-fi"), Triple("Neighbours of Jasmine St.", "2021", "Family"),
            Triple("Cold Case Riyadh", "2024", "Crime"), Triple("Brothers in Arms", "2023", "Action"), Triple("Moonlit Souq", "2025", "Romance"),
            Triple("The Long Shift", "2024", "Medical"), Triple("Pixel Pals", "2023", "Kids"), Triple("Afterhours", "2025", "Thriller"),
        ).mapIndexed { i, (title, year, genre) ->
            Series(
                "${900 + i}", title, year, title.lowercase(), "s${i % 4}", "", "", "[Series synopsis from the provider]", genre,
                7.0 + (i % 4) * 0.4, now - if (i % 3 == 0) 86400L * (1 + i / 3) else 30 * 86400L, "",
            )
        }
        return Catalog.build(
            groups.mapIndexed { i, g -> Category("${i + 1}", g) }, live,
            movieGroups.mapIndexed { i, g -> Category("m$i", g) }, movies,
            listOf("Arabic", "Turkish", "English", "Kids").mapIndexed { i, g -> Category("s$i", g) }, series,
        ) { l, m, s -> "$l channels · $m movies · $s series · demo" }
    }

    fun guide(): Guide {
        val titles = listOf(
            "Saudi League: Al Hilal v Al Nassr", "Basketball Live", "Qatar Stars League", "Evening Drama", "Classic Gulf Comedy",
            "True Crime Files", "Snapped", "News Bulletin", "Newshour", "DW News", "Murder Comes to Town", "Tennis: Quarter-final",
        )
        val now = nowSecs()
        val hour = now - now % 1800 - 1800
        return Guide(titles.mapIndexed { i, title ->
            var t = hour - (i % 3) * 900L
            "demo$i" to (0 until 14).map { k ->
                val len = listOf(30, 60, 45, 90)[(i + k) % 4] * 60L
                Programme(t, t + len, if (k == 0) title else titles[(i + k) % titles.size], "", "").also { t += len }
            }
        }.toMap())
    }

    fun seriesInfo(): SeriesInfo {
        val names = listOf("The Return", "Old Debts", "Crossroads", "Under the Same Roof", "What the Wind Knows", "Before Dawn")
        return SeriesInfo((1..3).map { season ->
            season to names.mapIndexed { i, n -> Episode("$season-$i", season, i + 1, n, "mp4", listOf(42, 45, 48)[i % 3] * 60, "", "") }
        })
    }
}
