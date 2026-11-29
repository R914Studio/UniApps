package com.r914studio.unitv

// The Series tab: posters with category chips on the left, and the picked
// series on the right with Resume, its seasons and episodes. Port of the
// iPad app's SeriesView.swift.

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.SwapVert
import androidx.compose.material.icons.outlined.Movie
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.util.Locale

/** "NEW EP" when the series changed this recently. */
private const val NEW_EPISODE_SECS = 7 * 86400L

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SeriesView() {
    val model = App.model
    val searching = (model.search[Tab.Series] ?: "").isNotBlank()
    val items = model.seriesItems
    val cat = model.catalog ?: return
    val shown = model.seriesSelected?.let { cat.series(it) } ?: items.firstOrNull()?.let { cat.series[it] }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val panelW = minOf(400.dp, maxWidth * 0.4f)
        Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) { SectionTitle(if (searching) "Results" else "Series", items.size) }
                    AppButton(
                        icon = Icons.Filled.SwapVert,
                        label = "Sort: ${if (model.seriesSort == VodSort.Added) "Recently updated" else model.seriesSort.label}", height = 40.dp,
                    ) { model.seriesSort = model.seriesSort.next }
                }
                if (!searching) FilterChips(cat.seriesCategories, model.library.favSeries.size, model.seriesFilter) { model.seriesFilter = it }
                if (items.isEmpty()) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        T(if (model.seriesFilter == Filter.Favourites) "No favourite series yet. Tap ☆ on a series to add it." else "No series here.", size = 16.sp, color = Theme.muted)
                    }
                } else {
                    PullToRefreshBox(isRefreshing = model.loading, onRefresh = { model.reload(force = true) }, modifier = Modifier.fillMaxSize()) {
                        LazyVerticalGrid(
                            GridCells.Adaptive(150.dp), Modifier.fillMaxSize(),
                            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalArrangement = Arrangement.spacedBy(22.dp),
                            contentPadding = PaddingValues(bottom = 20.dp),
                        ) {
                            items(items, key = { "s" + cat.series[it].id }) { i ->
                                val s = cat.series[i]
                                SeriesPoster(s, s.id == shown?.id)
                            }
                        }
                    }
                }
            }
            if (shown != null) SeriesPanel(shown, Modifier.width(panelW).fillMaxHeight())
        }
    }
}

@Composable
private fun SeriesPoster(series: Series, selected: Boolean) {
    val model = App.model
    ContextMenuBox(
        actions = {
            listOf(MenuAction(if (model.library.isFavSeries(series.id)) "Remove from favourites" else "Add to favourites") {
                model.library = model.library.toggleFavSeries(series.id)
            })
        },
        onClick = {
            if (model.seriesSelected != series.id) model.seriesSeason = null
            model.seriesSelected = series.id
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Box(Modifier.border(2.dp, if (selected) Theme.accent else Color.Transparent, RoundedCornerShape(10.dp))) {
                PosterImage(series.cover, series.title)
                if (nowSecs() - series.lastModified < NEW_EPISODE_SECS) {
                    Badge("NEW EP", Modifier.align(Alignment.TopStart).padding(8.dp), fill = Theme.accent, color = Theme.bg)
                } else if (model.library.isFavSeries(series.id)) {
                    Icon(Icons.Filled.Star, null, tint = Theme.accent, modifier = Modifier.align(Alignment.TopStart).padding(10.dp).size(20.dp))
                }
                if (series.rating > 0) Badge(String.format(Locale.US, "★ %.1f", series.rating), Modifier.align(Alignment.TopEnd).padding(8.dp))
            }
            T(series.title, size = 14.sp, weight = FontWeight.SemiBold, lines = 1)
            T(
                listOf(series.year, series.genre.split(",").firstOrNull()?.trim() ?: "").filter { it.isNotEmpty() }.joinToString(" · "),
                size = 12.sp, color = Theme.muted, lines = 1,
            )
        }
    }
}

@Composable
private fun SeriesPanel(series: Series, modifier: Modifier) {
    val model = App.model
    val info = model.seriesInfo(series.id)

    /** What Resume plays: the last episode if unfinished, else the one after it, else the first. With its label. */
    fun resumeTarget(info: SeriesInfo): Pair<Episode, String>? {
        val last = model.library.lastEpisode[series.id]?.let { info.episode(it) }
        val pick: Pair<Episode, String>? = when {
            last != null && model.library.progress[episodeKey(last.id)]?.finished == true ->
                info.next(last.id)?.let { it to "Play" } ?: (last to "Watch again")
            last != null -> last to "Resume"
            else -> info.first()?.let { it to "Play" }
        }
        return pick?.let { it.first to "${it.second} S${it.first.season} · E${it.first.num}" }
    }

    val target = info?.let { resumeTarget(it) }
    val playing = (model.now?.media as? Media.Episode)?.series == series.id && model.player.isPlaying
    Column(
        modifier.clip(RoundedCornerShape(16.dp)).background(Theme.card).border(1.dp, Theme.line, RoundedCornerShape(16.dp)).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (playing) {
            MiniPlayer(Modifier.fillMaxWidth().aspectRatio(16f / 9f), radius = 12.dp)
            T(series.title, size = 21.sp, weight = FontWeight.Bold, lines = 1)
            model.now?.let { T("Now playing · ${it.title.split(" · ").last()} · ${it.subtitle}", size = 13.sp, color = Theme.accent, lines = 1) }
        } else {
            Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(12.dp))) {
                RemoteImage(
                    series.backdrop.ifEmpty { series.cover }, Modifier.fillMaxSize(),
                    if (series.backdrop.isEmpty()) PictureSize.Poster else PictureSize.Backdrop,
                ) { Box(Modifier.fillMaxSize().background(Theme.placeholder(series.title))) }
                Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = 0.85f)))))
                T(series.title, size = 26.sp, weight = FontWeight.Bold, color = Color.White, lines = 2, modifier = Modifier.align(Alignment.BottomStart).padding(16.dp))
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            val meta = buildList {
                if (series.year.isNotEmpty()) add(series.year)
                series.genre.split(",").firstOrNull()?.trim()?.takeIf { it.isNotEmpty() }?.let { add(it) }
                if (info != null) add(if (info.seasons.size == 1) "1 season" else "${info.seasons.size} seasons")
                if (series.rating > 0) add(String.format(Locale.US, "★ %.1f", series.rating))
            }
            for (m in meta) T(m, size = 13.sp, color = Theme.muted, lines = 1)
        }
        T(series.plot, size = 14.sp, color = Theme.text.copy(alpha = 0.85f), lines = 3)
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            AccentButton(target?.second ?: if (info == null) "Loading episodes…" else "No episodes", Modifier.weight(1f), enabled = target != null) {
                target?.let { model.playEpisode(series.id, it.first) }
            }
            if (series.trailer.isNotEmpty()) {
                AppButton(kind = ButtonKind.Soft, icon = Icons.Outlined.Movie, height = 48.dp, description = "Trailer") { openTrailer(series.trailer) }
            }
            StarButton(model.library.isFavSeries(series.id), Modifier.clip(RoundedCornerShape(10.dp)).background(Theme.raised), size = 48.dp) {
                model.library = model.library.toggleFavSeries(series.id)
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(Theme.line))
        if (info != null && info.seasons.isNotEmpty()) {
            val season = model.seriesSeason?.takeIf { n -> info.seasons.any { it.first == n } } ?: target?.first?.season ?: info.seasons[0].first
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (n in info.seasons.map { it.first }) Chip(if (n == 0) "Specials" else "Season $n", n == season) { model.seriesSeason = n }
            }
            val episodes = info.seasons.firstOrNull { it.first == season }?.second ?: emptyList()
            LazyColumn(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                items(episodes, key = { it.id }) { ep -> EpisodeRow(series, ep, ep.id == target?.first?.id) }
            }
        } else if (info == null) {
            Box(Modifier.fillMaxWidth().padding(top = 20.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = Theme.accent) }
            Spacer(Modifier.weight(1f))
        } else {
            Spacer(Modifier.weight(1f))
        }
    }
}

@Composable
private fun EpisodeRow(series: Series, episode: Episode, current: Boolean) {
    val model = App.model
    val progress = model.library.progress[episodeKey(episode.id)]
    ContextMenuBox(
        actions = {
            buildList {
                add(MenuAction("Play") { model.playEpisode(series.id, episode) })
                add(MenuAction("Play from the start") { model.playEpisode(series.id, episode, fromStart = true) })
                if (model.downloads.item(episodeKey(episode.id)) == null) add(MenuAction("Download") { model.downloadEpisode(series.id, episode) })
            }
        },
        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(if (current) Theme.accentSoft else Color.Transparent),
        onClick = { model.playEpisode(series.id, episode) },
    ) {
        Row(Modifier.padding(8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.size(80.dp, 48.dp).clip(RoundedCornerShape(8.dp))) {
                RemoteImage(episode.image, Modifier.fillMaxSize(), PictureSize.Poster) { Box(Modifier.fillMaxSize().background(Theme.placeholder(series.title))) }
                if (episode.image.isEmpty() || current) {
                    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = if (episode.image.isEmpty()) 0f else 0.45f)))
                    T("E${episode.num}", size = 14.sp, weight = FontWeight.Bold, color = Color.White, modifier = Modifier.align(Alignment.Center))
                }
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                T(episode.title, size = 14.sp, weight = FontWeight.SemiBold, lines = 1)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (episode.durationSecs > 0) T(formatMinutes(episode.durationSecs.toDouble()), size = 12.sp, color = Theme.muted)
                    ProgressLine(progress?.let { if (it.finished) 1.0 else it.fraction } ?: 0.0, Modifier.weight(1f))
                }
            }
            DownloadButton(episodeKey(episode.id)) { model.downloadEpisode(series.id, episode) }
            Icon(Icons.Filled.PlayArrow, null, tint = if (current) Theme.accent else Theme.muted, modifier = Modifier.width(30.dp).size(18.dp))
        }
    }
}
