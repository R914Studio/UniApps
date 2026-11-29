package com.r914studio.unitv

// The Downloads tab: movies and episodes saved on the tablet, with what's
// still downloading. Tap to play, swipe left to delete. Port of the iPad
// app's DownloadsView.swift.

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.SyncProblem
import androidx.compose.material.icons.outlined.DownloadForOffline
import androidx.compose.material.icons.outlined.FileDownload
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun DownloadsView() {
    val model = App.model
    val downloads = model.downloads
    var confirmDeleteAll by remember { mutableStateOf(false) }
    val q = (model.search[Tab.Downloads] ?: "").trim().lowercase()
    val items = downloads.items.filter { q.isEmpty() || q in it.title.lowercase() || q in it.seriesTitle.lowercase() }
    val movies = items.filter { it.kind == DownloadKind.movie }.sortedByDescending { it.added }
    val series = items.filter { it.kind == DownloadKind.episode }.groupBy { it.seriesID }.entries
        .sortedBy { it.value.firstOrNull()?.seriesTitle ?: "" }
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            SectionTitle("Downloads", downloads.items.size)
            T("Using ${formatBytes(downloads.usedBytes)} · ${formatBytes(downloads.freeBytes)} free on this tablet", size = 13.sp, color = Theme.muted, modifier = Modifier.weight(1f))
            if (downloads.items.isNotEmpty()) AppButton(icon = Icons.Filled.Delete, label = "Delete all", height = 40.dp) { confirmDeleteAll = true }
        }
        if (items.isEmpty()) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Column(Modifier.widthIn(max = 460.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Icon(Icons.Outlined.DownloadForOffline, null, tint = Theme.muted, modifier = Modifier.size(52.dp))
                    Text(
                        if (downloads.items.isEmpty()) "Nothing downloaded yet. Tap the download button on a movie or an episode to watch it offline."
                        else "No downloads match the search.",
                        color = Theme.muted, fontSize = 16.sp, textAlign = TextAlign.Center,
                    )
                }
            }
        } else {
            LazyColumn(Modifier.fillMaxSize()) {
                if (movies.isNotEmpty()) {
                    stickyHeader(key = "h-movies") { Header("Movies") }
                    items(movies, key = { it.id }) { DownloadRow(it) }
                }
                for ((sid, eps) in series) {
                    stickyHeader(key = "h-$sid") { Header(eps.firstOrNull()?.seriesTitle ?: "Series") }
                    items(eps.sortedWith(compareBy({ it.season }, { it.episode })), key = { it.id }) { DownloadRow(it) }
                }
            }
        }
    }
    if (confirmDeleteAll) {
        AlertDialog(
            onDismissRequest = { confirmDeleteAll = false },
            containerColor = Theme.card,
            title = { Text("Delete all downloads?", color = Theme.text) },
            text = { Text("This frees ${formatBytes(downloads.usedBytes)} on your tablet.", color = Theme.muted) },
            confirmButton = {
                TextButton({
                    downloads.deleteAll()
                    confirmDeleteAll = false
                }) { Text("Delete all ${downloads.items.size} downloads", color = Theme.live) }
            },
            dismissButton = { TextButton({ confirmDeleteAll = false }) { Text("Cancel", color = Theme.text) } },
        )
    }
}

@Composable
private fun Header(title: String) {
    T(title, size = 17.sp, weight = FontWeight.Bold, modifier = Modifier.fillMaxWidth().background(Theme.bg).padding(vertical = 6.dp))
}

@Composable
private fun DownloadRow(item: DownloadItem) {
    val model = App.model
    val downloads = model.downloads
    val progress = model.library.progress[item.id]
    val swipe = rememberSwipeToDismissBoxState(confirmValueChange = {
        if (it == SwipeToDismissBoxValue.EndToStart) downloads.delete(item.id)
        it == SwipeToDismissBoxValue.EndToStart
    })
    SwipeToDismissBox(
        swipe, enableDismissFromStartToEnd = false,
        backgroundContent = {
            Box(Modifier.fillMaxSize().background(Theme.live).padding(end = 24.dp), contentAlignment = Alignment.CenterEnd) {
                Icon(Icons.Filled.Delete, "Delete", tint = Color.White)
            }
        },
    ) {
        ContextMenuBox(
            actions = {
                buildList {
                    if (item.state == DownloadState.done) {
                        add(MenuAction("Play") { model.playDownload(item) })
                        add(MenuAction("Play from the start") { model.playDownload(item, fromStart = true) })
                    }
                    if (item.state == DownloadState.downloading || item.state == DownloadState.queued) add(MenuAction("Pause") { downloads.pause(item.id) })
                    if (item.state == DownloadState.paused) add(MenuAction("Resume") { downloads.resume(item.id) })
                    add(MenuAction(if (item.state == DownloadState.done) "Delete download" else "Cancel download", destructive = true) { downloads.delete(item.id) })
                }
            },
            modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = 88.dp).background(Theme.card),
            onClick = { if (item.state == DownloadState.done) model.playDownload(item) },
        ) {
            Row(Modifier.padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Box(Modifier.size(112.dp, 64.dp).clip(RoundedCornerShape(8.dp))) {
                    RemoteImage(item.image, Modifier.fillMaxSize(), PictureSize.Poster) {
                        Box(Modifier.fillMaxSize().background(Theme.placeholder(item.seriesTitle.ifEmpty { item.title })), contentAlignment = Alignment.Center) {
                            if (item.kind == DownloadKind.episode) T("E${item.episode}", size = 16.sp, weight = FontWeight.Bold, color = Color.White)
                        }
                    }
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    T(if (item.kind == DownloadKind.episode) "S${item.season} · E${item.episode} · ${item.title}" else item.title, size = 16.sp, weight = FontWeight.SemiBold, lines = 1)
                    when (item.state) {
                        DownloadState.done -> Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                            T(listOf(formatBytes(item.total), if (item.durationSecs > 0) formatMinutes(item.durationSecs.toDouble()) else "").filter { it.isNotEmpty() }.joinToString(" · "), size = 13.sp, color = Theme.muted)
                            if (progress != null && progress.pos > 0) ProgressLine(if (progress.finished) 1.0 else progress.fraction, Modifier.widthIn(max = 160.dp))
                        }
                        DownloadState.downloading, DownloadState.queued, DownloadState.paused -> {
                            ProgressLine(item.fraction, Modifier.widthIn(max = 360.dp), height = 4.dp)
                            T(
                                if (item.state == DownloadState.queued) "Waiting…"
                                else "${if (item.state == DownloadState.paused) "Paused · " else ""}${(item.fraction * 100).toInt()}% · ${formatBytes(item.received)} of ${formatBytes(item.total)}",
                                size = 13.sp, color = if (item.state == DownloadState.paused) Theme.muted else Theme.accent,
                            )
                            if (item.state == DownloadState.paused && item.error.isNotEmpty()) T(item.error, size = 12.sp, color = Theme.muted, lines = 2)
                        }
                        DownloadState.failed -> T(item.error.ifEmpty { "Download failed." }, size = 13.sp, color = Theme.live, lines = 2)
                    }
                }
                when (item.state) {
                    DownloadState.done -> {
                        Box(Modifier.size(48.dp).clip(CircleShape).background(Theme.accent).pressable { model.playDownload(item) }, contentAlignment = Alignment.Center) {
                            Icon(Icons.Filled.PlayArrow, "Play", tint = Theme.bg)
                        }
                        AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.Delete, description = "Delete download") { downloads.delete(item.id) }
                    }
                    DownloadState.downloading, DownloadState.queued -> {
                        AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.Pause, label = "Pause") { downloads.pause(item.id) }
                        AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.Close, description = "Cancel download") { downloads.cancel(item.id) }
                    }
                    DownloadState.paused -> {
                        AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.PlayArrow, label = "Resume") { downloads.resume(item.id) }
                        AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.Close, description = "Cancel download") { downloads.cancel(item.id) }
                    }
                    DownloadState.failed -> {
                        AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.Refresh, label = "Retry") { downloads.retry(item.id) }
                        AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.Delete, description = "Delete download") { downloads.delete(item.id) }
                    }
                }
            }
            Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(1.dp).background(Theme.line))
        }
    }
}

/**
 * Download a movie or episode: an arrow, a progress ring while it downloads
 * (tap to pause, tap again to resume; long-press to cancel), a check when
 * it's on the tablet.
 */
@Composable
fun DownloadButton(id: String, boxed: Boolean = false, height: Dp = touchSize, start: () -> Unit) {
    val downloads = App.model.downloads
    val item = downloads.item(id)
    var confirmDelete by remember { mutableStateOf(false) }
    var menu by remember { mutableStateOf(false) }
    val haptic = LocalHapticFeedback.current
    Box {
        Box(
            Modifier
                .defaultMinSize(minWidth = height, minHeight = height)
                .size(height)
                .clip(RoundedCornerShape(10.dp))
                .background(if (boxed) Theme.raised else Color.Transparent)
                .pressable(
                    onLongClick = {
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        if (item != null) menu = true
                    },
                ) {
                    when (item?.state) {
                        null -> start()
                        DownloadState.queued, DownloadState.downloading -> downloads.pause(id)
                        DownloadState.paused -> downloads.resume(id)
                        DownloadState.failed -> downloads.retry(id)
                        DownloadState.done -> confirmDelete = true
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            val tint = when (item?.state) {
                DownloadState.done -> Theme.accent
                DownloadState.failed -> Theme.live
                else -> Theme.text
            }
            when (item?.state) {
                null -> Icon(Icons.Outlined.FileDownload, "Download", tint = tint, modifier = Modifier.size(22.dp))
                DownloadState.queued, DownloadState.downloading, DownloadState.paused -> {
                    val paused = item.state == DownloadState.paused
                    Box(contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(
                            progress = { maxOf(item.fraction, 0.02).toFloat() }, modifier = Modifier.size(22.dp),
                            color = if (paused) Theme.muted else Theme.accent, trackColor = Theme.lineStronger, strokeWidth = 3.dp,
                        )
                        Icon(
                            if (paused) Icons.Filled.PlayArrow else Icons.Filled.Pause,
                            if (paused) "Paused ${(item.fraction * 100).toInt()}% · Resume" else "Downloading ${(item.fraction * 100).toInt()}%",
                            tint = if (paused) Theme.text else Theme.accent, modifier = Modifier.size(10.dp),
                        )
                    }
                }
                DownloadState.done -> Icon(Icons.Filled.CheckCircle, "Downloaded · Delete", tint = tint, modifier = Modifier.size(22.dp))
                DownloadState.failed -> Icon(Icons.Filled.SyncProblem, "Retry download", tint = tint, modifier = Modifier.size(22.dp))
            }
        }
        DropdownMenu(menu, { menu = false }, containerColor = Theme.raised) {
            if (item != null && item.state != DownloadState.done) {
                if (item.state == DownloadState.paused) DropdownMenuItem({ Text("Resume", color = Theme.text) }, { menu = false; downloads.resume(id) })
                if (item.state == DownloadState.downloading || item.state == DownloadState.queued) {
                    DropdownMenuItem({ Text("Pause", color = Theme.text) }, { menu = false; downloads.pause(id) })
                }
                DropdownMenuItem({ Text("Cancel download", color = Theme.live) }, { menu = false; downloads.cancel(id) })
            } else if (item?.state == DownloadState.done) {
                DropdownMenuItem({ Text("Delete download", color = Theme.live) }, { menu = false; downloads.delete(id) })
            }
        }
    }
    if (confirmDelete) {
        AlertDialog(
            onDismissRequest = { confirmDelete = false },
            containerColor = Theme.card,
            title = { Text("Delete this download?", color = Theme.text) },
            text = { Text("It will be removed from this tablet. You can download it again later.", color = Theme.muted) },
            confirmButton = {
                TextButton({
                    downloads.delete(id)
                    confirmDelete = false
                }) { Text("Delete download", color = Theme.live) }
            },
            dismissButton = { TextButton({ confirmDelete = false }) { Text("Cancel", color = Theme.text) } },
        )
    }
}
