package com.r914studio.unitv

// The sliding banners at the top of Movies and Series (a few titles, one at
// a time: swipe sideways or tap the dots), the Series banner page, the
// seasons and episodes under it, and the search bar that opens from the
// header's search button. The same file is in the tablet and phone apps;
// only PHONE_LAYOUT differs. Port of the iPad app's Banner.swift and
// SeriesView.swift.

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Cancel
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.Movie
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.flow.drop
import java.util.Locale

/** The phone lays banners out upright (picture over the details); the tablet side by side. */
const val PHONE_LAYOUT = false

/** Width of an episode card (Series, under the banner). */
val EPISODE_CARD_WIDTH: Dp = if (PHONE_LAYOUT) 210.dp else 250.dp

/** Pages that slide sideways, with dots under them to show and pick the page. */
@Composable
fun BannerPager(count: Int, page: Int, setPage: (Int) -> Unit, content: @Composable (Int) -> Unit) {
    val pager = rememberPagerState(initialPage = page.coerceIn(0, maxOf(count - 1, 0))) { count }
    val haptic = LocalHapticFeedback.current
    val modelPage by rememberUpdatedState(page)
    val onPage by rememberUpdatedState(setPage)
    // The pager tells the model where it settles after a swipe (not where it
    // starts: a banner scrolled back into view starts where it was left)...
    LaunchedEffect(pager) {
        snapshotFlow { pager.settledPage }.drop(1).collect {
            if (it != modelPage) {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                onPage(it)
            }
        }
    }
    // ...and turns when the model's page changes (a dot tapped, a poster picked).
    LaunchedEffect(page, count) {
        val target = page.coerceIn(0, maxOf(count - 1, 0))
        if (pager.settledPage != target && !pager.isScrollInProgress) pager.animateScrollToPage(target)
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val height = if (PHONE_LAYOUT) maxWidth * 9 / 16 + 250.dp else 360.dp
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            HorizontalPager(pager, Modifier.fillMaxWidth().height(height), pageSpacing = 12.dp) { i ->
                Box(Modifier.fillMaxSize()) { content(i) }
            }
            if (count > 1) PageDots(count, pager.currentPage) { setPage(it) }
        }
    }
}

/** One dot per page; the current one is a longer green bar. Tap a dot to go there. */
@Composable
fun PageDots(count: Int, page: Int, pick: (Int) -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
        for (i in 0 until count) {
            val w by animateDpAsState(if (i == page) 22.dp else 8.dp, tween(200), label = "dot")
            Box(
                Modifier.height(30.dp).pressable { pick(i) }.padding(horizontal = 4.dp)
                    .semantics { contentDescription = "Page ${i + 1} of $count" },
                contentAlignment = Alignment.Center,
            ) {
                Box(Modifier.size(width = w, height = 8.dp).clip(CircleShape).background(if (i == page) Theme.accent else Theme.lineStronger))
            }
        }
    }
}

/** The Movies banner: the picked movie, then those new this week. */
@Composable
fun MovieBanner() {
    val model = App.model
    val cat = model.catalog ?: return
    val items = model.movieBannerItems
    if (items.isEmpty()) return
    BannerPager(items.size, model.movieBanner, { model.movieBanner = it }) { i ->
        MovieHero(cat.movies[items[i]])
    }
}

/** The Series banner: the picked series, then those with new episodes. */
@Composable
fun SeriesBanner() {
    val model = App.model
    val cat = model.catalog ?: return
    val items = model.seriesBannerItems
    if (items.isEmpty()) return
    BannerPager(items.size, model.seriesBanner, { model.seriesBanner = it }) { i ->
        SeriesHero(cat.series[items[i]])
    }
}

/** What Resume plays: the last episode if unfinished, else the one after it, else the first. With its label. */
fun resumeTarget(model: AppModel, series: Series, info: SeriesInfo): Pair<Episode, String>? {
    val last = model.library.lastEpisode[series.id]?.let { info.episode(it) }
    val pick: Pair<Episode, String>? = when {
        last != null && model.library.progress[episodeKey(last.id)]?.finished == true ->
            info.next(last.id)?.let { it to "Play" } ?: (last to "Watch again")
        last != null -> last to "Resume"
        else -> info.first()?.let { it to "Play" }
    }
    return pick?.let { it.first to "${it.second} S${it.first.season} · E${it.first.num}" }
}

/** One page of the Series banner: the picture (or the video, when one of its episodes plays), details, Resume, trailer and ☆. */
@Composable
fun SeriesHero(series: Series) {
    val model = App.model
    val info = model.seriesInfo(series.id)
    val target = info?.let { resumeTarget(model, series, it) }
    val playing = (model.now?.media as? Media.Episode)?.series == series.id && model.player.isPlaying
    val shape = RoundedCornerShape(16.dp)
    val card = Modifier.fillMaxSize().clip(shape).background(Theme.hero).border(1.dp, Theme.line, shape)
    if (PHONE_LAYOUT) {
        Column(card) {
            Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f)) { HeroArt(series, playing) }
            HeroDetails(series, info, target, playing, Modifier.weight(1f).padding(14.dp))
        }
    } else {
        Row(card) {
            HeroDetails(series, info, target, playing, Modifier.weight(1f).fillMaxHeight().padding(40.dp))
            Box(Modifier.weight(1f).fillMaxHeight()) { HeroArt(series, playing) }
        }
    }
}

@Composable
private fun HeroArt(series: Series, playing: Boolean) {
    if (playing) {
        MiniPlayer(Modifier.fillMaxSize().padding(if (PHONE_LAYOUT) 0.dp else 14.dp), radius = if (PHONE_LAYOUT) 0.dp else 12.dp)
        return
    }
    Box(Modifier.fillMaxSize()) {
        RemoteImage(
            series.backdrop.ifEmpty { series.cover }, Modifier.fillMaxSize(),
            if (series.backdrop.isEmpty()) PictureSize.Poster else PictureSize.Backdrop,
        ) { Box(Modifier.fillMaxSize().background(Theme.placeholder(series.title))) }
        if (PHONE_LAYOUT) {
            Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(60.dp).background(Brush.verticalGradient(listOf(Color.Transparent, Theme.hero))))
        } else {
            Box(Modifier.width(90.dp).fillMaxHeight().background(Brush.horizontalGradient(listOf(Theme.hero, Color.Transparent))))
        }
    }
}

@Composable
private fun HeroDetails(series: Series, info: SeriesInfo?, target: Pair<Episode, String>?, playing: Boolean, modifier: Modifier) {
    val model = App.model
    Column(modifier, verticalArrangement = Arrangement.spacedBy(if (PHONE_LAYOUT) 8.dp else 12.dp)) {
        if (nowSecs() - series.lastModified < BANNER_NEW_SECS) Badge("New episodes this week", fill = Theme.accentSoft, color = Theme.accent)
        T(series.title, size = if (PHONE_LAYOUT) 24.sp else 40.sp, weight = FontWeight.Bold, lines = 2)
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(if (PHONE_LAYOUT) 10.dp else 14.dp)) {
            val meta = buildList {
                if (series.year.isNotEmpty()) add(series.year)
                series.genre.split(",").firstOrNull()?.trim()?.takeIf { it.isNotEmpty() }?.let { add(it) }
                if (info != null) add(if (info.seasons.size == 1) "1 season" else "${info.seasons.size} seasons")
                if (series.rating > 0) add(String.format(Locale.US, "★ %.1f", series.rating))
            }
            for (m in meta) T(m, size = if (PHONE_LAYOUT) 12.sp else 13.sp, color = Theme.muted, lines = 1)
        }
        if (playing) {
            model.now?.let { T("Now playing · ${it.title.split(" · ").last()} · ${it.subtitle}", size = 13.sp, weight = FontWeight.SemiBold, color = Theme.accent, lines = 1) }
        }
        T(series.plot, size = if (PHONE_LAYOUT) 14.sp else 15.sp, color = Theme.text.copy(alpha = 0.85f), lines = 3)
        Spacer(Modifier.weight(1f))
        val h = if (PHONE_LAYOUT) 46.dp else 48.dp
        Row(horizontalArrangement = Arrangement.spacedBy(if (PHONE_LAYOUT) 8.dp else 10.dp), verticalAlignment = Alignment.CenterVertically) {
            AccentButton(
                target?.second ?: if (info == null) "Loading episodes…" else "No episodes",
                if (PHONE_LAYOUT) Modifier.weight(1f) else Modifier.widthIn(min = 200.dp, max = 320.dp),
                height = h, enabled = target != null,
            ) { target?.let { model.playEpisode(series.id, it.first) } }
            if (series.trailer.isNotEmpty()) {
                AppButton(kind = ButtonKind.Soft, icon = Icons.Outlined.Movie, height = h, description = "Trailer") { openTrailer(series.trailer) }
            }
            StarButton(model.library.isFavSeries(series.id), Modifier.clip(RoundedCornerShape(10.dp)).background(Theme.raised), size = h) {
                model.library = model.library.toggleFavSeries(series.id)
            }
        }
    }
}

/** Under the banner: the season chips and that season's episodes in a row that scrolls sideways; another season slides its episodes in. */
@Composable
fun SeasonsAndEpisodes(series: Series) {
    val model = App.model
    val info = model.seriesInfo(series.id)
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (info == null) {
            SectionTitle("Episodes")
            CircularProgressIndicator(color = Theme.accent, modifier = Modifier.padding(vertical = 16.dp).size(28.dp))
            return@Column
        }
        if (info.seasons.isEmpty()) return@Column
        val target = resumeTarget(model, series, info)
        val season = model.seriesSeason?.takeIf { n -> info.seasons.any { it.first == n } } ?: target?.first?.season ?: info.seasons[0].first
        val episodes = info.seasons.firstOrNull { it.first == season }?.second ?: emptyList()
        SectionTitle("Episodes", episodes.size)
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 2.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (n in info.seasons.map { it.first }) Chip(if (n == 0) "Specials" else "Season $n", n == season) { model.seriesSeason = n }
        }
        AnimatedContent(
            targetState = season,
            transitionSpec = {
                val forward = targetState > initialState
                (slideInHorizontally(tween(300)) { if (forward) it else -it } + fadeIn(tween(300))) togetherWith
                    (slideOutHorizontally(tween(300)) { if (forward) -it / 3 else it / 3 } + fadeOut(tween(200)))
            },
            label = "season",
        ) { shownSeason ->
            val eps = info.seasons.firstOrNull { it.first == shownSeason }?.second ?: emptyList()
            LazyRow(horizontalArrangement = Arrangement.spacedBy(if (PHONE_LAYOUT) 12.dp else 16.dp), contentPadding = PaddingValues(vertical = 2.dp)) {
                items(eps.size, key = { it }) { k -> EpisodeCard(series, eps[k], eps[k].id == target?.first?.id) }
            }
        }
    }
}

/** One episode: its picture (or "E3"), progress, title, length and the download button. Tap to play. */
@Composable
fun EpisodeCard(series: Series, episode: Episode, current: Boolean) {
    val model = App.model
    val progress = model.library.progress[episodeKey(episode.id)]
    val w = EPISODE_CARD_WIDTH
    ContextMenuBox(
        actions = {
            buildList {
                add(MenuAction("Play") { model.playEpisode(series.id, episode) })
                add(MenuAction("Play from the start") { model.playEpisode(series.id, episode, fromStart = true) })
                if (model.downloads.item(episodeKey(episode.id)) == null) add(MenuAction("Download") { model.downloadEpisode(series.id, episode) })
            }
        },
        modifier = Modifier.width(w),
        onClick = { model.playEpisode(series.id, episode) },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val shape = RoundedCornerShape(10.dp)
            Box(Modifier.width(w).aspectRatio(16f / 9f).clip(shape).border(2.dp, if (current) Theme.accent else Color.Transparent, shape)) {
                RemoteImage(episode.image, Modifier.fillMaxSize(), PictureSize.Poster) {
                    Box(Modifier.fillMaxSize().background(Theme.placeholder(series.title)))
                }
                Box(
                    Modifier.align(Alignment.Center).size(42.dp).clip(CircleShape).background(if (current) Theme.accent else Color.Black.copy(alpha = 0.7f)),
                    contentAlignment = Alignment.Center,
                ) { Icon(Icons.Filled.PlayArrow, null, tint = if (current) Theme.bg else Color.White, modifier = Modifier.size(22.dp)) }
                Badge("E${episode.num}", Modifier.padding(8.dp))
                if (progress != null && progress.pos > 0) {
                    ProgressLine(if (progress.finished) 1.0 else progress.fraction, Modifier.align(Alignment.BottomCenter).padding(8.dp))
                }
            }
            Row(Modifier.width(w), verticalAlignment = Alignment.Top) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    T(episode.title, size = 13.sp, weight = FontWeight.SemiBold, color = if (current) Theme.accent else Theme.text, lines = 2)
                    if (episode.durationSecs > 0) T(formatMinutes(episode.durationSecs.toDouble()), size = 12.sp, color = Theme.muted)
                }
                DownloadButton(episodeKey(episode.id), height = 36.dp) { model.downloadEpisode(series.id, episode) }
            }
        }
    }
}

// MARK: - Search

/** The header's search button: opens the search bar (or closes it). */
@Composable
fun SearchButton() {
    val model = App.model
    val searching = (model.search[model.tab] ?: "").isNotBlank()
    val kind = if (model.searchOpen || searching) ButtonKind.Soft else if (PHONE_LAYOUT) ButtonKind.Ghost else ButtonKind.Outline
    AppButton(kind = kind, icon = Icons.Filled.Search, description = "Search") {
        if (model.searchOpen) model.closeSearch() else model.searchOpen = true
    }
}

/** The search bar under the header: wide, with the keyboard up straight away, so what's typed is easy to see. Cancel closes it. */
@Composable
fun SearchBar() {
    val model = App.model
    val focus = remember { FocusRequester() }
    val focusManager = LocalFocusManager.current
    val text = model.search[model.tab] ?: ""
    val set = { v: String ->
        model.search[model.tab] = v
        model.playerPage = false
    }
    LaunchedEffect(model.tab) { runCatching { focus.requestFocus() } }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(
            Modifier
                .weight(1f)
                .height(48.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(Theme.surface)
                .border(1.5.dp, Theme.accent.copy(alpha = 0.7f), RoundedCornerShape(12.dp))
                .padding(start = 14.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(Icons.Filled.Search, null, tint = Theme.accent, modifier = Modifier.size(20.dp))
            Box(Modifier.weight(1f)) {
                if (text.isEmpty()) T(model.searchHint, size = 17.sp, color = Theme.muted, lines = 1)
                BasicTextField(
                    text, set, singleLine = true,
                    textStyle = TextStyle(color = Theme.text, fontSize = 17.sp),
                    cursorBrush = SolidColor(Theme.accent),
                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(onSearch = { focusManager.clearFocus() }),
                    modifier = Modifier.fillMaxWidth().focusRequester(focus).semantics { contentDescription = "Search" },
                )
            }
            if (text.isNotEmpty()) {
                Box(Modifier.size(36.dp).pressable { set("") }, contentAlignment = Alignment.Center) {
                    Icon(Icons.Filled.Cancel, "Clear search", tint = Theme.muted, modifier = Modifier.size(20.dp))
                }
            }
        }
        Text(
            "Cancel", color = Theme.accent, fontSize = 16.sp, fontWeight = FontWeight.SemiBold,
            modifier = Modifier.pressable {
                focusManager.clearFocus()
                model.closeSearch()
            }.padding(horizontal = 4.dp, vertical = 10.dp),
        )
    }
}

/** The ✕ in the corner of a Continue watching tile. */
@Composable
fun RemoveFromContinueButton(modifier: Modifier = Modifier, onClick: () -> Unit) {
    Box(
        modifier.size(40.dp).pressable(onClick = onClick).semantics { contentDescription = "Remove from Continue watching" },
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.size(26.dp).clip(CircleShape).background(Color.Black.copy(alpha = 0.75f)), contentAlignment = Alignment.Center) {
            Icon(Icons.Filled.Close, null, tint = Color.White, modifier = Modifier.size(15.dp))
        }
    }
}
