package com.r914studio.unidown

// The single UniDown screen: logo, link box, status, results (mirrors
// Web-App/static/index.html). Port of ContentView.swift.

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.slideInVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp

@Composable
fun ContentView(model: AppModel) {
    Box(Modifier.fillMaxSize().background(Theme.bg)) {
        BoxWithConstraints(Modifier.fillMaxSize().safeDrawingPadding().imePadding()) {
            // The page is at most 1080 wide and centred; the grid fills it with 200+ wide cards.
            val side = max(12.dp, (maxWidth - 1080.dp) / 2 + 12.dp)
            val logoWidth = min(340.dp, maxWidth * 0.72f)
            LazyVerticalGrid(
                columns = GridCells.Adaptive(200.dp),
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = side, end = side, top = 18.dp, bottom = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                full("top") {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        LogoView(Modifier.width(logoWidth).padding(bottom = 14.dp))
                        SearchBar(model)
                        Text(
                            model.status.ifEmpty { " " },
                            style = interStyle(14.7.sp, color = if (model.statusIsError) Theme.accentBright else Theme.muted),
                            textAlign = TextAlign.Center,
                            modifier = Modifier.fillMaxWidth().heightIn(min = 22.dp).padding(top = 8.dp),
                        )
                    }
                }
                val result = model.result
                if (model.isLoading) {
                    skeleton()
                } else if (result != null) {
                    full("header-${result.token}") {
                        AnimatedVisibility(true, enter = fadeIn() + slideInVertically { it / 8 }) {
                            ResultsHeader(model, result)
                        }
                    }
                    if (result.hasBothKinds) full("tabs") { Box { FilterTabs(model, result) } }
                    val visible = result.items.filter { model.filter == MediaFilter.All || it.kind == model.filter.key }
                    items(visible, key = { "${result.token}-${it.index}" }) { item ->
                        MediaCard(model, result, item)
                    }
                }
                full("footer") {
                    Text(
                        "UniDown · For personal use. Only download content you have the right to save.",
                        style = interStyle(12.sp, color = Theme.faint),
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth().padding(top = 22.dp),
                    )
                }
            }
        }
    }
}

private fun LazyGridScope.full(key: String, content: @Composable () -> Unit) {
    item(key = key, span = { GridItemSpan(maxLineSpan) }) { content() }
}

private fun LazyGridScope.skeleton() {
    full("skeleton-lines") {
        BoxWithConstraints(Modifier.fillMaxWidth().padding(top = 8.dp)) {
            val w = maxWidth
            Column {
                SkeletonBar(Modifier.width(w * 0.4f).height(16.dp).padding(bottom = 0.dp))
                Box(Modifier.height(10.dp))
                SkeletonBar(Modifier.width(w * 0.7f).height(16.dp))
                Box(Modifier.height(8.dp))
            }
        }
    }
    items(3, key = { "skeleton-$it" }) {
        SkeletonBar(Modifier.fillMaxWidth().aspectRatio(1f / 1.3f))
    }
}
