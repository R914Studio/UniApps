package com.r914studio.unitv

// The Movies tab on the phone: a sliding banner with the picked movie and
// those new this week, picture on top and details under it, Continue watching scrolling
// sideways, then all movies as posters (three a row) with category chips and
// sorting. Port of the iPhone app's MoviesView.swift.

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.SwapVert
import androidx.compose.material.icons.outlined.Movie
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.Locale

/** Shown as "New this week" when added this recently. */
private const val NEW_SECS = 7 * 86400L

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MoviesView() {
    val model = App.model
    val searching = (model.search[Tab.Movies] ?: "").isNotBlank()
    val items = model.movieItems
    val cat = model.catalog ?: return
    val grid = rememberLazyGridState()
    val scope = rememberCoroutineScope()
    PullToRefreshBox(isRefreshing = model.loading, onRefresh = { model.reload(force = true) }, modifier = Modifier.fillMaxSize()) {
        LazyVerticalGrid(
            POSTER_COLUMNS, state = grid, modifier = Modifier.fillMaxSize(),
            horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(16.dp),
            contentPadding = androidx.compose.foundation.layout.PaddingValues(bottom = 20.dp),
        ) {
            // The picked movie and those new this week; swipe to see the next.
            if (!searching) item(span = { GridItemSpan(maxLineSpan) }, key = "hero") { MovieBanner() }
            if (!searching) item(span = { GridItemSpan(maxLineSpan) }, key = "continue") { ContinueWatching() }
            item(span = { GridItemSpan(maxLineSpan) }, key = "title") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) { SectionTitle(if (searching) "Results" else "All movies", items.size) }
                    AppButton(icon = Icons.Filled.SwapVert, label = model.movieSort.label, height = 36.dp, description = "Sort: ${model.movieSort.label}") { model.movieSort = model.movieSort.next }
                }
            }
            if (!searching) {
                item(span = { GridItemSpan(maxLineSpan) }, key = "chips") {
                    FilterChips(cat.movieCategories, model.library.favMovies.size, model.movieFilter) { model.movieFilter = it }
                }
            }
            if (items.isEmpty()) {
                item(span = { GridItemSpan(maxLineSpan) }, key = "empty") {
                    Box(Modifier.fillMaxWidth().height(120.dp), contentAlignment = Alignment.Center) {
                        T(if (model.movieFilter == Filter.Favourites) "No favourite movies yet. Tap ☆ on a movie to add it." else "No movies here.", size = 16.sp, color = Theme.muted)
                    }
                }
            } else {
                items(items, key = { "m$it" }) { i ->
                    MoviePoster(cat.movies[i]) {
                        // Picked from the search results: close the search so the banner shows it.
                        if (searching) model.closeSearch()
                        model.movieSelected = cat.movies[i].id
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

/** Three posters a row on a phone (more on a big one). */
val POSTER_COLUMNS = GridCells.Adaptive(104.dp)

@Composable
fun MovieHero(movie: Movie) {
    val model = App.model
    val info = model.vodInfo(movie.id)
    val progress = model.library.progress[movieKey(movie.id)]?.takeIf { it.resumable }
    val trailer = info?.trailer?.ifEmpty { null } ?: movie.trailer.ifEmpty { null }
    Column(
        Modifier.fillMaxSize().clip(RoundedCornerShape(16.dp)).background(Theme.hero)
            .border(1.dp, Theme.line, RoundedCornerShape(16.dp)),
    ) {
        val backdrop = info?.backdrop?.ifEmpty { null }
        Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f)) {
            RemoteImage(backdrop ?: movie.poster, Modifier.fillMaxSize(), if (backdrop != null) PictureSize.Backdrop else PictureSize.Poster) {
                Box(Modifier.fillMaxSize().background(Theme.placeholder(movie.title)))
            }
            Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(70.dp).background(Brush.verticalGradient(listOf(Color.Transparent, Theme.hero))))
            if (nowSecs() - movie.added < NEW_SECS) Badge("New this week", Modifier.padding(10.dp), fill = Theme.accentSoft, color = Theme.accent)
        }
        Column(Modifier.weight(1f).padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            T(movie.title, size = 24.sp, weight = FontWeight.Bold, lines = 2)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                for (m in meta(movie, info)) T(m, size = 12.sp, color = Theme.muted, lines = 1)
                if (movie.is4K) {
                    T("4K", size = 10.sp, weight = FontWeight.Bold, color = Theme.muted,
                        modifier = Modifier.border(1.dp, Theme.muted, RoundedCornerShape(4.dp)).padding(horizontal = 5.dp, vertical = 2.dp))
                }
            }
            T(info?.plot ?: "Loading details…", size = 14.sp, color = Theme.text.copy(alpha = 0.85f), lines = 3)
            info?.cast?.takeIf { it.isNotEmpty() }?.let { T("With $it", size = 12.sp, color = Theme.muted, lines = 1) }
            Spacer(Modifier.weight(1f))
            Row(Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                AccentButton(if (progress != null) "Resume" else "Play", Modifier.weight(1f), height = 46.dp) { model.playMovie(movie.id) }
                if (progress != null) {
                    AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.SkipPrevious, height = 46.dp, description = "Play from the start") {
                        model.playMovie(movie.id, fromStart = true)
                    }
                }
                if (trailer != null) {
                    AppButton(kind = ButtonKind.Soft, icon = Icons.Outlined.Movie, height = 46.dp, description = "Trailer") { openTrailer(trailer) }
                }
                DownloadButton(movieKey(movie.id), boxed = true, height = 46.dp) { model.downloadMovie(movie.id) }
                StarButton(model.library.isFavMovie(movie.id), Modifier.clip(RoundedCornerShape(10.dp)).background(Theme.raised), size = 46.dp) {
                    model.library = model.library.toggleFavMovie(movie.id)
                }
            }
        }
    }
}

private fun meta(movie: Movie, info: VodInfo?): List<String> {
    val out = mutableListOf<String>()
    if (movie.year.isNotEmpty()) out.add(movie.year)
    val g = info?.genre
    if (!g.isNullOrEmpty()) out.add(g.replace(", ", " · ")) else out.add(App.model.catalog?.movieCategory(movie.categoryID) ?: "")
    info?.durationSecs?.takeIf { it > 0 }?.let { out.add(formatMinutes(it.toDouble()).replace(" min", "m")) }
    if (movie.rating > 0) out.add(String.format(Locale.US, "★ %.1f", movie.rating))
    return out.filter { it.isNotEmpty() }
}

/** Movies started and not finished; the one playing comes first and plays in its tile. */
@Composable
private fun ContinueWatching() {
    val model = App.model
    val player = model.player
    val playing = (model.now?.media as? Media.Movie)?.takeIf { player.isPlaying }?.id
    val list = model.library.continueMovies().filter { it.first != playing }.toMutableList()
    val now = model.now
    if (playing != null && now != null) {
        list.add(0, playing to (model.library.progress[movieKey(playing)] ?: WatchProgress(0.0, 0.0, 0, now.title)))
    }
    val shown = list.take(10)
    if (shown.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        SectionTitle("Continue watching")
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            for ((id, p) in shown) {
                Column(Modifier.width(230.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (id == playing) {
                        MiniPlayer(Modifier.fillMaxWidth().aspectRatio(16f / 9f))
                    } else {
                        ContextMenuBox(
                            actions = {
                                listOf(
                                    MenuAction("Resume") { model.playMovie(id) },
                                    MenuAction("Play from the start") { model.playMovie(id, fromStart = true) },
                                    MenuAction("Details") { model.movieSelected = id },
                                    MenuAction("Remove from Continue watching", destructive = true) {
                                        model.library = model.library.copy(progress = model.library.progress - movieKey(id))
                                    },
                                )
                            },
                            modifier = Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(10.dp)),
                            onClick = { model.playMovie(id) },
                        ) {
                            RemoteImage(p.image, Modifier.fillMaxSize(), if ("w1280" in p.image) PictureSize.Backdrop else PictureSize.Poster) {
                                Box(Modifier.fillMaxSize().background(Theme.placeholder(p.title)))
                            }
                            Box(Modifier.align(Alignment.Center).size(48.dp).clip(CircleShape).background(Color.Black.copy(alpha = 0.85f)), contentAlignment = Alignment.Center) {
                                Icon(Icons.Filled.PlayArrow, "Play", tint = Color.White, modifier = Modifier.size(24.dp))
                            }
                            ProgressLine(p.fraction, Modifier.align(Alignment.BottomCenter), height = 4.dp)
                            RemoveFromContinueButton(Modifier.align(Alignment.TopEnd)) {
                                model.library = model.library.copy(progress = model.library.progress - movieKey(id))
                            }
                        }
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        T(p.title, size = 13.sp, weight = FontWeight.SemiBold, lines = 1, modifier = Modifier.weight(1f))
                        val tl = player.timeline
                        if (id == playing && tl != null) {
                            T("${if (tl.paused) "Paused" else "Playing"} · ${formatMinutes(tl.end - tl.pos)} left", size = 12.sp, color = Theme.accent, lines = 1)
                        } else if (id != playing) {
                            T("${formatMinutes(p.dur - p.pos)} left", size = 12.sp, color = Theme.muted, lines = 1)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun MoviePoster(movie: Movie, select: () -> Unit) {
    val model = App.model
    val selected = model.movieSelected == movie.id
    val progress = model.library.progress[movieKey(movie.id)]
    ContextMenuBox(
        actions = {
            buildList {
                add(MenuAction("Play") { model.playMovie(movie.id) })
                if (model.downloads.item(movieKey(movie.id)) == null) add(MenuAction("Download") { model.downloadMovie(movie.id) })
                add(MenuAction(if (model.library.isFavMovie(movie.id)) "Remove from favourites" else "Add to favourites") {
                    model.library = model.library.toggleFavMovie(movie.id)
                })
            }
        },
        onClick = select,
        onDoubleClick = { model.playMovie(movie.id) },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Box(Modifier.border(2.dp, if (selected) Theme.accent else Color.Transparent, RoundedCornerShape(10.dp))) {
                PosterImage(movie.poster, movie.title)
                if (movie.rating > 0) Badge(String.format(Locale.US, "★ %.1f", movie.rating), Modifier.align(Alignment.TopEnd).padding(5.dp))
                if (model.library.isFavMovie(movie.id)) {
                    Icon(Icons.Filled.Star, null, tint = Theme.accent, modifier = Modifier.align(Alignment.TopStart).padding(7.dp).size(16.dp))
                }
                if (progress != null && progress.pos > 0) ProgressLine(progress.fraction, Modifier.align(Alignment.BottomCenter).padding(6.dp))
            }
            T(movie.title, size = 13.sp, weight = FontWeight.SemiBold, lines = 1)
            T(listOf(movie.year, model.catalog?.movieCategory(movie.categoryID) ?: "").filter { it.isNotEmpty() }.joinToString(" · "), size = 11.sp, color = Theme.muted, lines = 1)
        }
    }
}

/** A 2:3 poster, or a tinted placeholder with the title while it loads. */
@Composable
fun PosterImage(url: String, title: String) {
    RemoteImage(url, Modifier.fillMaxWidth().aspectRatio(2f / 3f).clip(RoundedCornerShape(10.dp)), PictureSize.Poster) {
        Box(Modifier.fillMaxSize().background(Theme.placeholder(title))) {
            T(title, size = 13.sp, weight = FontWeight.Bold, lines = 3, modifier = Modifier.align(Alignment.BottomStart).padding(8.dp))
        }
    }
}

/** "All", "Favourites" and the categories, scrolling sideways. */
@Composable
fun FilterChips(categories: List<Category>, favourites: Int, selection: Filter, select: (Filter) -> Unit) {
    Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 2.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Chip("All", selection == Filter.All) { select(Filter.All) }
        if (favourites > 0) Chip("★ Favourites ($favourites)", selection == Filter.Favourites) { select(Filter.Favourites) }
        for (c in categories.filter { it.count > 0 }) Chip(c.name, selection == Filter.Category(c.id)) { select(Filter.Category(c.id)) }
    }
}

/** Opens a YouTube trailer (a video id or a full link). */
fun openTrailer(code: String) {
    val link = if (code.startsWith("http")) code else "https://www.youtube.com/watch?v=$code"
    runCatching {
        App.context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(link)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}
