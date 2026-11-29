package com.r914studio.unitv

// The Live tab on the phone: categories as a chip row, the channel list, and
// over it the picked channel's preview with Watch, Catch-up and its schedule
// (in a sheet). Port of the iPhone app's LiveView.swift.

import android.content.Context
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.FormatListBulleted
import androidx.compose.material.icons.filled.CalendarMonth
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.DragHandle
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.SwapVert
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay

private val ROW_HEIGHT = 62.dp

@Composable
fun LiveView() {
    val model = App.model
    if (model.liveGuide) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            CategoryChips()
            GuideView()
        }
    } else {
        Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (model.liveSelected?.let { model.catalog?.live(it) } != null) LivePanel(Modifier.fillMaxWidth())
            ChannelList(Modifier.weight(1f))
        }
    }
}

/** All, Favourites and the categories as a sideways chip row. */
@Composable
private fun CategoryChips() {
    val model = App.model
    val searching = (model.search[Tab.Live] ?: "").isNotBlank()
    val pick = { f: Filter ->
        model.liveFilter = f
        model.search[Tab.Live] = ""
    }
    Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 2.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Chip("All channels", !searching && model.liveFilter == Filter.All) { pick(Filter.All) }
        Chip("★ Favourites", !searching && model.liveFilter == Filter.Favourites) { pick(Filter.Favourites) }
        for (c in model.orderedLiveCategories) Chip(c.name, !searching && model.liveFilter == Filter.Category(c.id)) { pick(Filter.Category(c.id)) }
    }
}

// MARK: - Channel list

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ChannelList(modifier: Modifier) {
    val model = App.model
    val items = model.liveItems
    val q = (model.search[Tab.Live] ?: "").trim()
    val title = when {
        q.isNotEmpty() -> "Results for “$q”"
        else -> when (val f = model.liveFilter) {
            Filter.All -> "All channels"
            Filter.Favourites -> "Favourites"
            is Filter.Category -> model.catalog?.liveCategory(f.id) ?: ""
        }
    }
    val now by produceState(nowSecs()) {
        while (true) {
            delay(30_000)
            value = nowSecs()
        }
    }
    val list = rememberLazyListState()
    Column(modifier.fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        CategoryChips()
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val labels = maxWidth > 360.dp
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                T(title, size = 18.sp, weight = FontWeight.Bold, lines = 1, modifier = Modifier.weight(1f, fill = false))
                Box(Modifier.size(7.dp).clip(CircleShape).background(Theme.live))
                T(clock(now), size = 12.sp, color = Theme.muted, lines = 1)
                Spacer(Modifier.weight(1f))
                var sorting by remember { mutableStateOf(false) }
                Box {
                    AppButton(icon = Icons.Filled.SwapVert, label = if (labels) "Sort" else "", height = 38.dp, description = "Sort: ${model.liveSort.label}") { sorting = true }
                    DropdownMenu(sorting, { sorting = false }, containerColor = Theme.raised) {
                        for (s in LiveSort.entries) {
                            DropdownMenuItem(
                                text = { Text(s.label, color = Theme.text) },
                                leadingIcon = { if (model.liveSort == s) Icon(Icons.Filled.Check, null, tint = Theme.accent) },
                                onClick = {
                                    model.liveSort = s
                                    sorting = false
                                },
                            )
                        }
                    }
                }
                AppButton(icon = Icons.Filled.CalendarMonth, label = if (labels) "Guide" else "", height = 38.dp, description = "TV guide") { model.liveGuide = true }
            }
        }
        if (items.isEmpty()) {
            Box(Modifier.fillMaxSize().clip(RoundedCornerShape(14.dp)).background(Theme.card), contentAlignment = Alignment.Center) {
                T(if (model.liveFilter == Filter.Favourites) "No favourites yet. Tap ☆ on a channel to add it." else "No channels here.", size = 16.sp, color = Theme.muted)
            }
        } else {
            val cat = model.catalog!!
            // Keep the picked channel in view.
            LaunchedEffect(model.liveSelected) {
                val id = model.liveSelected ?: return@LaunchedEffect
                val at = items.indexOfFirst { cat.live[it].id == id }
                if (at >= 0 && list.layoutInfo.visibleItemsInfo.none { it.index == at }) list.animateScrollToItem(maxOf(at - 2, 0))
            }
            PullToRefreshBox(
                isRefreshing = model.loading, onRefresh = { model.reload(force = true) },
                modifier = Modifier.fillMaxSize().clip(RoundedCornerShape(14.dp)).background(Theme.card).border(1.dp, Theme.line, RoundedCornerShape(14.dp)),
            ) {
                LazyColumn(state = list, modifier = Modifier.fillMaxSize()) {
                    items(items, key = { cat.live[it].id }) { i -> ChannelRow(cat.live[i]) }
                }
            }
        }
    }
}

@Composable
private fun ChannelRow(stream: LiveStream) {
    val model = App.model
    val selected = model.liveSelected == stream.id
    val fav = model.quickIndex(stream.id) != null
    val select = {
        model.liveSelected = stream.id
        if (!(model.now?.media == Media.Live(stream.id) && model.isPlaying)) model.playLive(stream.id, preview = true)
    }
    ContextMenuBox(
        actions = {
            listOf(
                MenuAction("Watch") { model.watchLive(stream.id) },
                MenuAction(if (fav) "Remove from Quick Access" else "Add to Quick Access") { model.toggleQuick(stream.id) },
            )
        },
        modifier = Modifier.fillMaxWidth().height(ROW_HEIGHT).background(if (selected) Theme.accentSoft else Color.Transparent),
        onClick = select,
        onDoubleClick = { model.watchLive(stream.id) },
    ) {
        if (selected) Box(Modifier.width(3.dp).fillMaxHeight().background(Theme.accent))
        Row(
            Modifier.fillMaxSize().padding(start = 12.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            T("${stream.num}", size = 12.sp, color = Theme.muted, modifier = Modifier.width(34.dp))
            ChannelLogo(stream, 42.dp)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                T(stream.title, size = 15.sp, weight = FontWeight.Bold, lines = 2)
                if (stream.quality.isNotEmpty()) T(stream.quality, size = 11.sp, weight = FontWeight.SemiBold, color = Theme.muted)
            }
            StarButton(fav) { model.toggleQuick(stream.id) }
        }
        Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(1.dp).background(Theme.line))
    }
}

/** A channel's logo on a tinted tile, or its initials until it loads. */
@Composable
fun ChannelLogo(stream: LiveStream, size: Dp) {
    Box(Modifier.size(size).clip(RoundedCornerShape(size * 0.2f)).background(Theme.placeholder(stream.title))) {
        RemoteImage(stream.icon, Modifier.fillMaxSize().padding(size * 0.12f), PictureSize.Logo, fit = true) {
            Text(
                initials(stream.title), color = Theme.text, fontSize = (size.value * 0.3f).sp, fontWeight = FontWeight.Bold,
                modifier = Modifier.align(Alignment.Center),
            )
        }
    }
}

// MARK: - Preview card

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun LivePanel(modifier: Modifier) {
    val model = App.model
    val stream = model.liveSelected?.let { model.catalog?.live(it) } ?: return
    var schedule by remember { mutableStateOf(false) }
    val now = nowSecs()
    val onNow = (model.guide?.programmes(stream.epgID) ?: emptyList()).firstOrNull { it.start <= now && now < it.stop }
    Column(
        modifier.clip(RoundedCornerShape(14.dp)).background(Theme.card)
            .border(1.dp, Theme.line, RoundedCornerShape(14.dp)).padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(10.dp))) { Preview(stream) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                T(stream.title, size = 16.sp, weight = FontWeight.Bold, lines = 1)
                T(
                    onNow?.let { "Now: ${it.title}" } ?: if (stream.quality.isEmpty()) "Channel ${stream.num}" else "Channel ${stream.num} · ${stream.quality}",
                    size = 12.sp, color = Theme.muted, lines = 1,
                )
            }
            if (model.now?.media == Media.Live(stream.id)) ResolutionBadge()
            AppButton(kind = ButtonKind.Ghost, icon = Icons.Filled.Close, height = 36.dp, description = "Close the preview") {
                if (model.now?.preview == true) model.stop()
                model.liveSelected = null
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AccentButton("Watch", Modifier.weight(1f), height = 42.dp) { model.watchLive(stream.id) }
            AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.CalendarMonth, label = "Schedule", height = 42.dp) {
                model.liveCatchup = false
                schedule = true
            }
            AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.History, height = 42.dp, enabled = stream.archiveDays > 0, description = "Catch-up") {
                model.liveCatchup = true
                schedule = true
            }
        }
    }
    if (schedule) {
        ModalBottomSheet(onDismissRequest = { schedule = false }, containerColor = Theme.card) {
            val catchup = model.liveCatchup && stream.archiveDays > 0
            Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                T(stream.title, size = 18.sp, weight = FontWeight.Bold, lines = 1)
                if (stream.archiveDays > 0) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Chip("Coming up", !catchup) { model.liveCatchup = false }
                        Chip("Catch-up", catchup) { model.liveCatchup = true }
                    }
                }
                Schedule(stream, catchup) { schedule = false }
            }
        }
    }
}

@Composable
private fun Preview(stream: LiveStream) {
    val model = App.model
    if (model.now?.media == Media.Live(stream.id) && (model.player.isPlaying || model.reconnecting)) {
        Box(Modifier.fillMaxSize()) {
            PlayerSurface(Modifier.fillMaxSize())
            Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures(onDoubleTap = { model.fullscreen = true }) })
            Badge("● LIVE", Modifier.padding(8.dp))
        }
    } else {
        Box(Modifier.fillMaxSize().background(Color.Black), contentAlignment = Alignment.Center) {
            ChannelLogo(stream, 64.dp)
            T("Tap the channel to preview", size = 12.sp, color = Theme.muted, modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 10.dp))
        }
    }
}

/** Upcoming programmes, or past ones to replay (catch-up). */
@Composable
private fun Schedule(stream: LiveStream, catchup: Boolean, played: () -> Unit = {}) {
    val model = App.model
    val now = nowSecs()
    val all = model.guide?.programmes(stream.epgID) ?: emptyList()
    val shown = if (catchup) {
        all.filter { it.stop <= now && it.start >= now - stream.archiveDays * 86400L }.reversed()
    } else {
        all.filter { it.stop > now }.take(30)
    }
    if (shown.isEmpty()) {
        T(
            if (catchup) "No past programmes in the guide." else "No programme info for this channel.", size = 14.sp, color = Theme.muted,
            modifier = Modifier.padding(top = 20.dp),
        )
        return
    }
    LazyColumn {
        itemsIndexed(shown, key = { _, p -> p.start }) { k, p ->
            val onNow = p.start <= now && now < p.stop
            Column {
                Row(
                    Modifier.fillMaxWidth().pressable {
                        if (catchup) { model.playCatchup(stream.id, p); played() } else if (onNow) { model.watchLive(stream.id); played() }
                    }.padding(vertical = 11.dp),
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    T(clock(p.start), size = 14.sp, color = if (onNow) Theme.accent else Theme.muted, modifier = Modifier.width(46.dp))
                    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        T(p.title, size = 15.sp, weight = FontWeight.SemiBold, lines = 2)
                        T(
                            if (catchup) "${dayLabel(p.start)} · ${p.minutes} min" else if (onNow) "On now" else if (k <= 1) "Up next" else "Later",
                            size = 12.sp, color = Theme.muted,
                        )
                        if (onNow) ProgressLine(p.progress(now), Modifier.widthIn(max = 160.dp))
                    }
                }
                Box(Modifier.fillMaxWidth().height(1.dp).background(Theme.line))
            }
        }
    }
}

// MARK: - TV guide

private val GUIDE_CHANNEL_COLUMN = 116.dp
private val GUIDE_ROW_HEIGHT = 58.dp
private val GUIDE_RULER = 36.dp
/** Width of one minute. */
private const val PX_PER_MINUTE = 4.4f

/** The TV guide grid: channels down the side (pinned), time across. Swipe sideways to move in time, up and down for more channels. */
@Composable
private fun GuideView() {
    val model = App.model
    var offset by remember { mutableFloatStateOf(0f) }
    val now = nowSecs()
    val t0 = now - now % 1800 - 1800
    val span = 26 * 60 * PX_PER_MINUTE
    val items = model.liveItems
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                T("TV guide", size = 18.sp, weight = FontWeight.Bold)
                T(
                    model.guide?.let { "${dayLabel(now)} · ${clock(now)} · ${it.channels} channels" } ?: "Downloading the guide…",
                    size = 12.sp, color = Theme.muted, lines = 1,
                )
            }
            AppButton(icon = Icons.AutoMirrored.Filled.FormatListBulleted, label = "Channels", height = 38.dp) { model.liveGuide = false }
        }
        BoxWithConstraints(
            Modifier.fillMaxSize().clip(RoundedCornerShape(14.dp)).background(Theme.card).border(1.dp, Theme.line, RoundedCornerShape(14.dp)),
        ) {
            val visible = maxWidth.value - GUIDE_CHANNEL_COLUMN.value
            val maxOffset = maxOf(span - visible, 0f)
            val cat = model.catalog
            Column(
                Modifier.fillMaxSize().pointerInput(maxOffset) {
                    detectHorizontalDragGestures { change, dx ->
                        change.consume()
                        offset = (offset - dx / density).coerceIn(0f, maxOffset)
                    }
                }
            ) {
                Ruler(t0, now, visible.dp, offset)
                if (cat != null) {
                    LazyColumn {
                        items(items, key = { cat.live[it].id }) { i -> GuideRow(cat.live[i], t0, now, visible.dp, offset) }
                    }
                }
            }
        }
    }
}

private fun xOf(t: Long, t0: Long, offset: Float): Float = (t - t0) / 60f * PX_PER_MINUTE - offset

@Composable
private fun Ruler(t0: Long, now: Long, width: Dp, offset: Float) {
    Row(Modifier.background(Theme.surface)) {
        T("Channels", size = 11.sp, weight = FontWeight.SemiBold, color = Theme.muted, modifier = Modifier.width(GUIDE_CHANNEL_COLUMN).padding(start = 10.dp).align(Alignment.CenterVertically))
        Box(Modifier.width(width).height(GUIDE_RULER).clip(RoundedCornerShape(0.dp)), contentAlignment = Alignment.CenterStart) {
            for (k in 0 until 53) {
                val t = t0 + k * 1800L
                val x = xOf(t, t0, offset)
                if (x < -80 || x > width.value) continue
                T(if (clock(t) == "00:00") dayLabel(t) else clock(t), size = 12.sp, weight = FontWeight.SemiBold, color = Theme.muted, lines = 1,
                    modifier = Modifier.offset(x = (x + 6).dp).requiredWidth(80.dp))
            }
            Badge(clock(now), Modifier.offset(x = (xOf(now, t0, offset) - 22).dp), fill = Theme.accent, color = Theme.bg)
        }
    }
}

@Composable
private fun GuideRow(s: LiveStream, t0: Long, now: Long, width: Dp, offset: Float) {
    val model = App.model
    val t1 = t0 + 26 * 3600L
    val progs = (model.guide?.programmes(s.epgID) ?: emptyList()).filter { it.stop > t0 && it.start < t1 }
    Column {
        Row {
            Row(
                Modifier.width(GUIDE_CHANNEL_COLUMN).height(GUIDE_ROW_HEIGHT).background(Theme.card).pressable { model.watchLive(s.id) }.padding(start = 8.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                ChannelLogo(s, 30.dp)
                T(s.title, size = 11.sp, weight = FontWeight.Bold, lines = 2)
            }
            Box(Modifier.width(width).height(GUIDE_ROW_HEIGHT).clip(RoundedCornerShape(0.dp)), contentAlignment = Alignment.CenterStart) {
                if (progs.isEmpty()) T("No programme info", size = 12.sp, color = Theme.disabled, modifier = Modifier.padding(start = 14.dp))
                for (p in progs) {
                    val onNow = p.start <= now && now < p.stop
                    val replay = p.stop <= now && s.archiveDays > 0 && p.start >= now - s.archiveDays * 86400L
                    val x0 = xOf(maxOf(p.start, t0), t0, offset)
                    val x1 = xOf(minOf(p.stop, t1), t0, offset)
                    if (x1 < 0 || x0 > width.value) continue
                    Column(
                        Modifier
                            .offset(x = (x0 + 2).dp)
                            // Long programmes are wider than the view: keep their left edge where it belongs.
                            .wrapContentWidth(Alignment.Start, unbounded = true)
                            .requiredWidth(maxOf(x1 - x0 - 4, 2f).dp)
                            .height(GUIDE_ROW_HEIGHT - 12.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(if (onNow) Theme.accentSoft else Theme.raised)
                            .border(1.dp, if (onNow) Theme.selectedLine else Color.Transparent, RoundedCornerShape(8.dp))
                            .pressable { if (onNow) model.watchLive(s.id) else if (replay) model.playCatchup(s.id, p) }
                            .padding(horizontal = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
                    ) {
                        T(p.title, size = 13.sp, weight = FontWeight.SemiBold, lines = 1, color = if (p.stop <= now && !replay) Theme.muted else Theme.text)
                        T("${clock(p.start)}–${clock(p.stop)}${if (replay) " · Catch-up" else ""}", size = 11.sp, color = Theme.muted, lines = 1)
                    }
                }
                Box(Modifier.offset(x = xOf(now, t0, offset).dp).width(2.dp).fillMaxHeight().background(Theme.accent))
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(Theme.line))
    }
}
