package com.r914studio.unidown

// The results: platform badge, title, author, bulk buttons, tabs and the media
// cards (thumbnail with kind / duration badges, size, quality and the
// download button), laid out for a phone held upright. Port of the iPhone
// app's ResultsView.swift and DownloadButton.swift.

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import coil.request.ImageRequest

/** Platform badge, title and author, with the bulk buttons under them. */
@Composable
fun ResultsHeader(model: AppModel, result: AnalyzeResult) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Meta(result)
        BulkButtons(model, result)
    }
}

@Composable
private fun Meta(result: AnalyzeResult) {
    val platform = Platforms.info(result.platform)
    Column {
        Row(
            Modifier
                .clip(CircleShape)
                .background(Theme.panel2)
                .border(1.dp, Theme.border, CircleShape)
                .padding(horizontal = 10.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(Theme.accent))
            Text(platform.name.uppercase(), style = interStyle(12.5.sp, FontWeight.SemiBold), letterSpacing = 0.75.sp)
        }
        SelectionContainer {
            Text(
                result.title, style = interStyle(16.sp, FontWeight.SemiBold), lineHeight = 24.sp,
                modifier = Modifier.padding(top = 6.dp, bottom = 2.dp),
            )
        }
        val author = result.author
        if (!author.isNullOrEmpty()) Text("by $author", style = interStyle(14.sp, color = Theme.muted))
    }
}

/** Bulk buttons (items are saved straight to the gallery, no ZIP). */
@Composable
private fun BulkButtons(model: AppModel, result: AnalyzeResult) {
    if (result.items.size <= 1) return
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (result.hasBothKinds && (result.videos.size > 1 || result.images.size > 1)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (result.videos.size > 1) Bulk(model, MediaFilter.Video, "Videos (${result.videos.size})", Modifier.weight(1f))
                if (result.images.size > 1) Bulk(model, MediaFilter.Image, "Images (${result.images.size})", Modifier.weight(1f))
            }
        }
        Bulk(
            model, MediaFilter.All,
            if (result.hasBothKinds) "Save everything (${result.items.size})" else "Save all ${result.items.size}",
            Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun Bulk(model: AppModel, filter: MediaFilter, label: String, modifier: Modifier) {
    DownloadButton(model.state(AppModel.bulkKey(filter)), label, DownloadStyle.Outline, modifier) { model.downloadAll(filter) }
}

@Composable
fun FilterTabs(model: AppModel, result: AnalyzeResult) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(Theme.panel)
            .border(1.dp, Theme.border, RoundedCornerShape(14.dp))
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Tab(model, MediaFilter.All, "All (${result.items.size})", Modifier.weight(1f))
        Tab(model, MediaFilter.Video, "Videos (${result.videos.size})", Modifier.weight(1f))
        Tab(model, MediaFilter.Image, "Images (${result.images.size})", Modifier.weight(1f))
    }
}

@Composable
private fun Tab(model: AppModel, filter: MediaFilter, label: String, modifier: Modifier) {
    val selected = model.filter == filter
    val shape = RoundedCornerShape(10.dp)
    Box(
        modifier
            .heightIn(min = 40.dp)
            .clip(shape)
            .background(if (selected) Theme.panel2 else Color.Transparent)
            .border(1.5.dp, if (selected) Theme.accent else Color.Transparent, shape)
            .clickable {
                model.filter = filter
                model.haptic(Haptic.Selection)
            }
            .semantics { this.selected = selected }
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, style = interStyle(14.sp, FontWeight.Medium, if (selected) Theme.accentBright else Theme.muted), maxLines = 1, softWrap = false)
    }
}

/** One media card: square thumbnail with kind / duration badges, size, quality and download button. */
@Composable
fun MediaCard(model: AppModel, result: AnalyzeResult, item: MediaItem) {
    val shape = RoundedCornerShape(Theme.radius)
    Column(
        Modifier
            .clip(shape)
            .background(Theme.panel)
            .border(1.dp, Theme.border, shape)
            .semantics { contentDescription = "${if (item.isVideo) "Video" else "Image"} ${item.index + 1}" },
    ) {
        Box(Modifier.fillMaxWidth().aspectRatio(1f)) {
            ThumbnailView(item, Modifier.fillMaxSize())
            Pill(
                if (item.isVideo) "▶ VIDEO" else "IMAGE",
                if (item.isVideo) Theme.accentBright else Theme.text,
                Modifier.align(Alignment.TopStart).padding(8.dp),
            )
            if (item.duration != null) {
                Pill(Format.duration(item.duration), Theme.text, Modifier.align(Alignment.BottomEnd).padding(8.dp))
            }
        }
        Column(Modifier.padding(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(Modifier.fillMaxWidth().height(34.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    item.dimsLabel(model.probedSizes[item.index]), style = interStyle(12.5.sp, color = Theme.muted),
                    maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
                )
                if (item.qualities.size > 1) QualityMenu(model, item)
            }
            LaunchedEffect(result.token, item.index) { model.probeSize(item) }
            DownloadButton(
                model.state(AppModel.cardKey(item.index)),
                "Save",
                DownloadStyle.Card,
                Modifier.fillMaxWidth(),
            ) { model.downloadItem(item) }
        }
    }
}

@Composable
private fun Pill(text: String, color: Color, modifier: Modifier) {
    Text(
        text, style = interStyle(10.5.sp, FontWeight.SemiBold, color), letterSpacing = 0.6.sp,
        modifier = modifier
            .clip(CircleShape)
            .background(Theme.panel.copy(alpha = 0.85f))
            .padding(horizontal = 9.dp, vertical = 4.dp),
    )
}

/** The <select class="quality"> equivalent. */
@Composable
private fun QualityMenu(model: AppModel, item: MediaItem) {
    var open by remember { mutableStateOf(false) }
    val selected = model.quality(item)
    val shape = RoundedCornerShape(10.dp)
    Box {
        Row(
            Modifier
                .heightIn(min = 34.dp)
                .clip(shape)
                .background(Theme.panel2)
                .border(1.dp, Theme.border, shape)
                .clickable { open = true }
                .padding(horizontal = 8.dp)
                .semantics { contentDescription = "Quality" },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(item.qualities.firstOrNull { it.id == selected }?.label ?: "", style = interStyle(12.5.sp), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text("⌃⌄", style = interStyle(9.sp, FontWeight.SemiBold))
        }
        DropdownMenu(open, { open = false }, containerColor = Theme.panel, border = androidx.compose.foundation.BorderStroke(1.dp, Theme.border)) {
            for (q in item.qualities) {
                DropdownMenuItem(
                    text = { Text(q.label, style = interStyle(14.sp, if (q.id == selected) FontWeight.SemiBold else FontWeight.Normal, if (q.id == selected) Theme.accentBright else Theme.text)) },
                    leadingIcon = { Text(if (q.id == selected) "✓" else " ", style = interStyle(14.sp, color = Theme.accentBright), modifier = Modifier.width(14.dp)) },
                    onClick = {
                        open = false
                        model.qualityChanged(item, q.id)
                    },
                )
            }
        }
    }
}

/** Thumbnail with the "▶" / "🖼" fallback when there's no preview. */
@Composable
private fun ThumbnailView(item: MediaItem, modifier: Modifier) {
    var failed by remember(item.preview?.url) { mutableStateOf(false) }
    val preview = item.preview
    Box(modifier.background(Theme.thumbBG), contentAlignment = Alignment.Center) {
        if (preview == null || failed) {
            Text(if (item.isVideo) "▶" else "🖼", fontSize = 42.sp, color = Theme.text.copy(alpha = 0.35f))
        }
        if (preview != null && !failed) {
            val context = LocalContext.current
            val request = remember(preview) {
                ImageRequest.Builder(context)
                    .data(preview.url)
                    .apply { preview.headers.forEach { (k, v) -> addHeader(k, v) } }
                    .size(600)
                    .crossfade(200)
                    .build()
            }
            AsyncImage(request, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop, onError = { failed = true })
        }
    }
}

// --------------------------------------------------------------------------
// The .dl button: primary style (or plain raised) with a bottom progress bar,
// plus "Saved ✓" (gold.deep) and "Failed, retry" (gold-outlined) states.
// --------------------------------------------------------------------------

enum class DownloadStyle { Card, Outline }

@Composable
fun DownloadButton(state: ButtonState, idleLabel: String, style: DownloadStyle, modifier: Modifier = Modifier, action: () -> Unit) {
    val label = when (state) {
        ButtonState.Idle -> idleLabel
        is ButtonState.Busy -> state.label
        is ButtonState.Done -> state.label
        is ButtonState.Failed -> state.label
    }
    val (fill, text, outline) = when (state) {
        is ButtonState.Done -> Triple(Theme.accentDeep, Theme.text, null)
        is ButtonState.Failed -> Triple(Theme.panel2, Theme.accentBright, Theme.accentDeep)
        else -> if (style == DownloadStyle.Card) Triple(Theme.panel2, Theme.accentBright, Theme.accent)
        else Triple(Theme.panel2, Theme.text, null)
    }
    PrimaryButton(
        onClick = action,
        modifier = modifier,
        enabled = !state.isBusy,
        fill = fill, label = text, outline = outline,
        padding = PaddingValues(horizontal = if (style == DownloadStyle.Card) 12.dp else 18.dp),
        minHeight = 44.dp,
        overlay = { if (state is ButtonState.Busy) ProgressBar(state.fraction, Modifier.align(Alignment.BottomCenter)) },
    ) { color ->
        Text(
            label, style = interStyle(14.5.sp, FontWeight.SemiBold, color),
            maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun ProgressBar(fraction: Double?, modifier: Modifier) {
    BoxWithConstraints(modifier.fillMaxWidth().height(3.dp).background(Theme.bg.copy(alpha = 0.4f))) {
        if (fraction != null) {
            val f by animateFloatAsState(fraction.toFloat().coerceIn(0f, 1f), tween(200), label = "progress")
            Box(Modifier.fillMaxHeight().fillMaxWidth(f).background(Theme.accentBright))
        } else {
            // indeterminate: a 35% bar sweeping across
            val sweep by rememberInfiniteTransition(label = "sweep").animateFloat(
                -0.35f, 1f, infiniteRepeatable(tween(1100, easing = LinearEasing), RepeatMode.Restart), label = "x",
            )
            Box(
                Modifier
                    .fillMaxHeight()
                    .width(maxWidth * 0.35f)
                    .offset(x = maxWidth * sweep)
                    .background(Theme.accentBright),
            )
        }
    }
}

/** Shimmering placeholder tile while a link is being checked. */
@Composable
fun SkeletonBar(modifier: Modifier) {
    val phase by rememberInfiniteTransition(label = "shimmer").animateFloat(
        -1f, 1f, infiniteRepeatable(tween(1400, easing = LinearEasing)), label = "phase",
    )
    BoxWithConstraints(modifier.clip(RoundedCornerShape(10.dp)).background(Theme.panel)) {
        Box(
            Modifier
                .fillMaxHeight()
                .width(maxWidth)
                .offset(x = maxWidth * phase)
                .background(androidx.compose.ui.graphics.Brush.horizontalGradient(listOf(Theme.panel, Theme.panel2, Theme.panel))),
        )
    }
}
