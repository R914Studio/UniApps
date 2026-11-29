package com.r914studio.unitv

// The Series tab, laid out like Movies: a sliding banner with the picked
// series and those with new episodes, the banner series' seasons with their
// episodes in a row that slides sideways (Banner.kt), then all series as
// posters with category chips and sorting. Same file in the tablet and
// phone apps. Port of the iPad app's SeriesView.swift.

import androidx.compose.foundation.border
import androidx.compose.ui.draw.clip
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.SwapVert
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.Locale

/** Posters in the Series grid. */
private val SERIES_COLUMNS = if (PHONE_LAYOUT) GridCells.Adaptive(104.dp) else GridCells.Adaptive(150.dp)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SeriesView() {
    val model = App.model
    val cat = model.catalog ?: return
    val searching = (model.search[Tab.Series] ?: "").isNotBlank()
    val items = model.seriesItems
    val shown = if (searching) null else model.seriesInBanner
    val grid = rememberLazyGridState()
    val scope = rememberCoroutineScope()
    PullToRefreshBox(isRefreshing = model.loading, onRefresh = { model.reload(force = true) }, modifier = Modifier.fillMaxSize()) {
        LazyVerticalGrid(
            SERIES_COLUMNS, state = grid, modifier = Modifier.fillMaxSize(),
            horizontalArrangement = Arrangement.spacedBy(if (PHONE_LAYOUT) 10.dp else 16.dp),
            verticalArrangement = Arrangement.spacedBy(if (PHONE_LAYOUT) 16.dp else 22.dp),
            contentPadding = PaddingValues(bottom = 30.dp),
        ) {
            if (shown != null) {
                item(span = { GridItemSpan(maxLineSpan) }, key = "banner") { SeriesBanner() }
                item(span = { GridItemSpan(maxLineSpan) }, key = "episodes") { SeasonsAndEpisodes(shown) }
            }
            val continuing = if (searching) emptyList() else model.library.continueSeries().take(10)
            if (continuing.isNotEmpty()) {
                item(span = { GridItemSpan(maxLineSpan) }, key = "continue") {
                    SeriesContinueWatching(continuing) { id ->
                        // Show the series at the top, with its seasons and episodes.
                        model.seriesSelected = id
                        scope.launch { grid.animateScrollToItem(0) }
                    }
                }
            }
            item(span = { GridItemSpan(maxLineSpan) }, key = "title") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) { SectionTitle(if (searching) "Results" else "All series", items.size) }
                    val sortLabel = if (model.seriesSort == VodSort.Added) "Recently updated" else model.seriesSort.label
                    AppButton(
                        icon = Icons.Filled.SwapVert,
                        label = if (PHONE_LAYOUT) (if (model.seriesSort == VodSort.Added) "Updated" else model.seriesSort.label) else "Sort: $sortLabel",
                        height = if (PHONE_LAYOUT) 36.dp else 40.dp, description = "Sort: $sortLabel",
                    ) { model.seriesSort = model.seriesSort.next }
                }
            }
            if (!searching) {
                item(span = { GridItemSpan(maxLineSpan) }, key = "chips") {
                    FilterChips(cat.seriesCategories, model.library.favSeries.size, model.seriesFilter) { model.seriesFilter = it }
                }
            }
            if (items.isEmpty()) {
                item(span = { GridItemSpan(maxLineSpan) }, key = "empty") {
                    Box(Modifier.fillMaxWidth().height(120.dp), contentAlignment = Alignment.Center) {
                        T(
                            if (model.seriesFilter == Filter.Favourites && !searching) "No favourite series yet. Tap ☆ on a series to add it." else "No series here.",
                            size = 15.sp, color = Theme.muted,
                        )
                    }
                }
            } else {
                items(items, key = { "s$it" }) { i ->
                    val s = cat.series[i]
                    SeriesPoster(s, s.id == shown?.id) {
                        // The banner turns to the picked series (it goes first). Picked from
                        // the search results: close the search so the banner shows it.
                        if (searching) model.closeSearch()
                        model.seriesSelected = s.id
                        scope.launch {
                            delay(60)
                            grid.animateScrollToItem(0)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SeriesPoster(series: Series, selected: Boolean, select: () -> Unit) {
    val model = App.model
    val pad = if (PHONE_LAYOUT) 5.dp else 8.dp
    ContextMenuBox(
        actions = {
            listOf(MenuAction(if (model.library.isFavSeries(series.id)) "Remove from favourites" else "Add to favourites") {
                model.library = model.library.toggleFavSeries(series.id)
            })
        },
        onClick = select,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Box(Modifier.border(2.dp, if (selected) Theme.accent else Color.Transparent, RoundedCornerShape(10.dp))) {
                PosterImage(series.cover, series.title)
                if (nowSecs() - series.lastModified < BANNER_NEW_SECS) {
                    Badge("NEW EP", Modifier.align(Alignment.TopStart).padding(pad), fill = Theme.accent, color = Theme.bg)
                } else if (model.library.isFavSeries(series.id)) {
                    Icon(Icons.Filled.Star, null, tint = Theme.accent, modifier = Modifier.align(Alignment.TopStart).padding(pad + 2.dp).size(if (PHONE_LAYOUT) 16.dp else 20.dp))
                }
                if (series.rating > 0) Badge(String.format(Locale.US, "★ %.1f", series.rating), Modifier.align(Alignment.TopEnd).padding(pad))
            }
            T(series.title, size = if (PHONE_LAYOUT) 13.sp else 14.sp, weight = FontWeight.SemiBold, lines = 1)
            T(
                listOf(series.year, series.genre.split(",").firstOrNull()?.trim() ?: "").filter { it.isNotEmpty() }.joinToString(" · "),
                size = if (PHONE_LAYOUT) 11.sp else 12.sp, color = Theme.muted, lines = 1,
            )
        }
    }
}

/** Series with an unfinished episode, to carry on watching. Tap a tile to see the series, ▶ to resume; ✕ takes one out. */
@Composable
private fun SeriesContinueWatching(list: List<Triple<String, String, WatchProgress>>, show: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(if (PHONE_LAYOUT) 12.dp else 14.dp)) {
        SectionTitle("Continue watching")
        androidx.compose.foundation.lazy.LazyRow(horizontalArrangement = Arrangement.spacedBy(if (PHONE_LAYOUT) 12.dp else 16.dp)) {
            items(list.size, key = { list[it].first }) { k ->
                val (series, ep, p) = list[k]
                SeriesContinueTile(series, ep, p, show)
            }
        }
    }
}

@Composable
private fun SeriesContinueTile(seriesID: String, episodeID: String, p: WatchProgress, show: (String) -> Unit) {
    val model = App.model
    // Asks for the episodes now, so a tap can play straight away.
    val info = model.seriesInfo(seriesID)
    // Plays the episode once the series' episodes are known; until then the banner shows the series.
    val resume = {
        val ep = info?.episode(episodeID)
        if (ep != null) model.playEpisode(seriesID, ep) else show(seriesID)
    }
    val forget = { model.library = model.library.copy(lastEpisode = model.library.lastEpisode - seriesID) }
    Column(Modifier.width(if (PHONE_LAYOUT) 230.dp else 300.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ContextMenuBox(
            actions = {
                listOf(
                    MenuAction("Resume") { resume() },
                    MenuAction("Episodes and details") { show(seriesID) },
                    MenuAction("Remove from Continue watching", destructive = true) { forget() },
                )
            },
            modifier = Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(10.dp)),
            onClick = { show(seriesID) },
        ) {
            RemoteImage(p.image, Modifier.fillMaxSize(), if ("w1280" in p.image) PictureSize.Backdrop else PictureSize.Poster) {
                Box(Modifier.fillMaxSize().background(Theme.placeholder(p.title)))
            }
            // ▶ resumes the episode straight away.
            Box(
                Modifier.align(Alignment.Center).size(56.dp).clip(CircleShape).background(Theme.accent).pressable { resume() }
                    .semantics { contentDescription = "Resume" },
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.Filled.PlayArrow, null, tint = Theme.bg, modifier = Modifier.size(28.dp))
            }
            ProgressLine(p.fraction, Modifier.align(Alignment.BottomCenter), height = 4.dp)
            RemoveFromContinueButton(Modifier.align(Alignment.TopEnd)) { forget() }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            T(p.title, size = if (PHONE_LAYOUT) 13.sp else 14.sp, weight = FontWeight.SemiBold, lines = 1, modifier = Modifier.weight(1f))
            T("${formatMinutes(p.dur - p.pos)} left", size = 12.sp, color = Theme.muted, lines = 1)
        }
    }
}
