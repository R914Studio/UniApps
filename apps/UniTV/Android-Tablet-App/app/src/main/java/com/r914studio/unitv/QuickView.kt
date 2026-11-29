package com.r914studio.unitv

// Quick Access, laid out like the Windows and iPad apps: the favourite
// channels as a list on the left (logo and name), the player on the right,
// and what's on now under it. "Edit order" lets rows be dragged, removed
// and added. Port of the iPad app's QuickView.swift.

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DragHandle
import androidx.compose.material.icons.filled.Equalizer
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay

private val LIST_WIDTH = 320.dp
private val MIN_LIST = 240.dp
private val ROW_HEIGHT = 56.dp
private val LOGO_SIZE = 38.dp
private val HEADER_HEIGHT = 56.dp
/** Room under the player for what's on now. */
private val INFO_HEIGHT = 96.dp
private val GAP = 16.dp

@Composable
fun QuickView() {
    var adding by remember { mutableStateOf(false) }
    BoxWithConstraints(Modifier.fillMaxSize().padding(bottom = 16.dp)) {
        val listW = maxOf(minOf(LIST_WIDTH, maxWidth * 0.34f), MIN_LIST)
        val rightW = maxWidth - listW - GAP
        // The player as big as fits with what's on now under it.
        val cardH = minOf(rightW * 9 / 16 + controlsHeight, maxHeight - INFO_HEIGHT - GAP)
        Row(horizontalArrangement = Arrangement.spacedBy(GAP)) {
            QuickList(Modifier.width(listW).fillMaxHeight()) { adding = true }
            Column(Modifier.width(rightW), verticalArrangement = Arrangement.spacedBy(GAP)) {
                PlayerCard(Modifier.fillMaxWidth().height(maxOf(cardH, 200.dp)), idle = "Pick a channel on the left")
                QuickNowOn()
            }
        }
    }
    if (adding) AddStreamDialog { adding = false }
}

/** The Quick Access channels: title, count and Edit order, then the rows. */
@Composable
private fun QuickList(modifier: Modifier, add: () -> Unit) {
    val model = App.model
    val q = (model.search[Tab.Quick] ?: "").trim().lowercase()
    val channels = model.settings.channels
    val rows = channels.indices.filter { q.isEmpty() || q in channels[it].name.lowercase() }
    val list = rememberLazyListState()
    val reorder = rememberReorderState(list) { from, to ->
        val cs = App.model.settings.channels
        val shown = cs.indices.filter { q.isEmpty() || q in cs[it].name.lowercase() }
        if (from !in shown.indices || to !in shown.indices) return@rememberReorderState false
        val m = cs.toMutableList()
        m.add(shown[to], m.removeAt(shown[from]))
        App.model.setChannels(m)
        true
    }
    // Keep the channel playing in view.
    LaunchedEffect(model.quickPlaying) {
        val i = model.quickPlaying ?: return@LaunchedEffect
        val at = rows.indexOf(i)
        if (at >= 0) list.animateScrollToItem(maxOf(at - 2, 0))
    }
    Column(
        modifier.clip(RoundedCornerShape(14.dp)).background(Theme.card).border(1.dp, Theme.line, RoundedCornerShape(14.dp)),
    ) {
        Row(Modifier.fillMaxWidth().height(HEADER_HEIGHT).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) { SectionTitle("Quick Access", rows.size) }
            AppButton(label = if (model.quickEditing) "Done" else "Edit order", height = 38.dp) { model.quickEditing = !model.quickEditing }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(Theme.line))
        if (channels.isEmpty() && !model.quickEditing) {
            Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                Text(
                    "Add channels with the ☆ in the Live tab, or tap Edit order to add your own.",
                    color = Theme.muted, fontSize = 15.sp, textAlign = TextAlign.Center,
                )
            }
        } else {
            LazyColumn(state = list, modifier = Modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(vertical = 4.dp)) {
                // Keys stay with the channel while it is dragged (a second copy of one gets "#2"...).
                val keys = HashMap<String, Int>()
                val rowKeys = rows.map { i -> channels[i].id.let { id -> val n = (keys[id] ?: 0) + 1; keys[id] = n; "$id#$n" } }
                itemsIndexed(rows, key = { at, _ -> rowKeys[at] }) { at, i ->
                    QuickRow(i, Modifier.reorderItem(reorder, at), reorder, at)
                }
                if (model.quickEditing) item { AddRow(add) }
            }
        }
    }
}

/** A channel's logo, or its initials on a tinted tile for streams of your own. */
@Composable
private fun QuickLogo(channel: Channel, size: Dp) {
    val s = if (channel.customURL.isEmpty()) App.model.catalog?.live(channel.streamID) else null
    if (s != null) {
        ChannelLogo(s, size)
    } else {
        Box(
            Modifier.size(size).clip(RoundedCornerShape(size * 0.2f)).background(Theme.placeholder(channel.name)),
            contentAlignment = Alignment.Center,
        ) {
            Text(initials(channel.name), color = Theme.text, fontSize = (size.value * 0.32f).sp, fontWeight = FontWeight.Bold)
        }
    }
}

@Composable
private fun QuickRow(index: Int, modifier: Modifier, reorder: ReorderState, at: Int) {
    val model = App.model
    val ch = model.settings.channels.getOrNull(index) ?: return
    val playing = model.quickPlaying == index
    val editing = model.quickEditing
    ContextMenuBox(
        actions = {
            listOf(
                MenuAction("Play") { model.playChannel(index) },
                MenuAction("Remove from Quick Access", destructive = true) {
                    model.setChannels(model.settings.channels.filterIndexed { k, _ -> k != index })
                },
            )
        },
        modifier = modifier.fillMaxWidth().height(ROW_HEIGHT).background(if (playing) Theme.accentSoft else Color.Transparent),
        onClick = { if (!editing) model.playChannel(index) },
    ) {
        if (playing) Box(Modifier.width(3.dp).fillMaxHeight().background(Theme.accent))
        Row(
            Modifier.fillMaxSize().padding(start = 4.dp, end = 8.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // The grip: drag it to move the channel (any time, as in the Live tab's categories).
            Box(Modifier.size(width = 30.dp, height = ROW_HEIGHT).reorderHandle(reorder, at), contentAlignment = Alignment.Center) {
                Icon(Icons.Filled.DragHandle, "Drag to move ${ch.name}", tint = Theme.disabled, modifier = Modifier.size(20.dp))
            }
            QuickLogo(ch, LOGO_SIZE)
            T(ch.name, size = 15.sp, weight = FontWeight.SemiBold, lines = 1, modifier = Modifier.weight(1f))
            if (editing) {
                Box(
                    Modifier.size(touchSize).pressable { model.setChannels(model.settings.channels.filterIndexed { k, _ -> k != index }) },
                    contentAlignment = Alignment.Center,
                ) {
                    Box(Modifier.size(28.dp).clip(CircleShape).background(Theme.lineStronger), contentAlignment = Alignment.Center) {
                        Icon(Icons.Filled.Close, "Remove ${ch.name}", tint = Theme.text, modifier = Modifier.size(16.dp))
                    }
                }
            } else if (playing) {
                Icon(Icons.Filled.Equalizer, null, tint = Theme.accent, modifier = Modifier.size(16.dp))
            }
        }
    }
}

@Composable
private fun AddRow(onClick: () -> Unit) {
    Row(
        Modifier
            .padding(horizontal = 12.dp, vertical = 8.dp)
            .fillMaxWidth()
            .height(ROW_HEIGHT - 10.dp)
            .drawBehind {
                drawRoundRect(
                    Theme.lineStrong, cornerRadius = androidx.compose.ui.geometry.CornerRadius(10.dp.toPx()),
                    style = Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 5.dp.toPx()))),
                )
            }
            .pressable(onClick = onClick),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Filled.Add, null, tint = Theme.muted, modifier = Modifier.size(18.dp))
        T("Add a stream", size = 15.sp, weight = FontWeight.SemiBold, color = Theme.muted)
    }
}

/** Under the player: the channel playing, what's on now (and how far in), and what's next. */
@Composable
private fun QuickNowOn() {
    val model = App.model
    val i = model.quickPlaying ?: return
    val ch = model.settings.channels.getOrNull(i) ?: return
    val stream = if (ch.customURL.isEmpty()) model.catalog?.live(ch.streamID) else null
    // Updated every 30 seconds.
    val now by produceState(nowSecs()) {
        while (true) {
            delay(30_000)
            value = nowSecs()
        }
    }
    Row(Modifier.padding(top = 2.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        QuickLogo(ch, 56.dp)
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                T(ch.name, size = 18.sp, weight = FontWeight.Bold, lines = 1, modifier = Modifier.weight(1f, fill = false))
                ResolutionBadge()
            }
            val progs = stream?.let { model.guide?.programmes(it.epgID) } ?: emptyList()
            val k = progs.indexOfFirst { it.start <= now && now < it.stop }
            if (k >= 0) {
                val cur = progs[k]
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    T("${clock(cur.start)} – ${clock(cur.stop)}", size = 13.sp, color = Theme.muted)
                    T(cur.title, size = 14.sp, weight = FontWeight.SemiBold, lines = 1)
                }
                ProgressLine(cur.progress(now), Modifier.widthIn(max = 420.dp))
                progs.getOrNull(k + 1)?.let { T("Next  ${clock(it.start)}  ${it.title}", size = 12.sp, color = Theme.muted, lines = 1) }
            } else {
                T(if (stream == null) "Your own stream" else "No programme info", size = 13.sp, color = Theme.muted)
            }
        }
        Spacer(Modifier.weight(1f))
    }
}
