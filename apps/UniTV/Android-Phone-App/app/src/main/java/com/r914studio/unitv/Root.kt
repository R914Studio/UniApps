package com.r914studio.unitv

// The app's frame on a phone held upright: header (logo, what's playing,
// Reload, Settings, and the search under them), the tab's page, the tabs
// along the bottom, and full screen (sideways) over everything. Port of the
// iPhone app's UNITVApp.swift.

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Cancel
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material.icons.outlined.DownloadForOffline
import androidx.compose.material.icons.outlined.LiveTv
import androidx.compose.material.icons.outlined.Movie
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material.icons.outlined.VideoLibrary
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex

fun Tab.icon(on: Boolean): ImageVector = when (this) {
    Tab.Quick -> if (on) Icons.Filled.Star else Icons.Outlined.StarOutline
    Tab.Live -> Icons.Outlined.LiveTv
    Tab.Movies -> Icons.Outlined.Movie
    Tab.Series -> Icons.Outlined.VideoLibrary
    Tab.Downloads -> Icons.Outlined.DownloadForOffline
}

@Composable
fun AppScreen() {
    val model = App.model
    // Back: leave full screen, then the big player, then the TV guide.
    BackHandler(enabled = model.fullscreen) { model.fullscreen = false }
    BackHandler(enabled = !model.fullscreen && model.playerPage) { model.playerPage = false }
    BackHandler(enabled = !model.fullscreen && !model.playerPage && model.tab == Tab.Live && model.liveGuide) { model.liveGuide = false }
    BackHandler(enabled = !model.fullscreen && !model.playerPage && model.tab == Tab.Series && model.seriesOpen) { model.seriesOpen = false }

    if (model.inPip) {
        // Picture-in-picture: only the video.
        Box(Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.Black)) {
            PlayerSurface(Modifier.fillMaxSize(), fullscreen = true)
        }
        return
    }
    Box(Modifier.fillMaxSize().background(Theme.bg)) {
        Column(Modifier.fillMaxSize().safeDrawingPadding()) {
            HeaderView()
            Box(Modifier.fillMaxWidth().height(1.dp).background(Theme.line))
            Box(Modifier.weight(1f).fillMaxWidth().padding(start = PAGE_PADDING, end = PAGE_PADDING, top = 12.dp)) { Content() }
            TabBar()
        }
        // Full screen covers everything, tabs included. A quick fade.
        AnimatedVisibility(model.fullscreen, Modifier.zIndex(1f), enter = fadeIn(), exit = fadeOut()) {
            FullscreenPlayer()
        }
    }
    if (model.showSettings) SettingsDialog { model.showSettings = false }
}

@Composable
private fun Content() {
    val model = App.model
    when {
        model.catalog == null && model.tab != Tab.Quick && model.tab != Tab.Downloads && !model.playerPage -> {
            Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
                if (model.loading) CircularProgressIndicator(color = Theme.accent, modifier = Modifier.padding(bottom = 14.dp))
                T(if (model.loading) "Loading your lists…" else "Connect in Settings to see your lists.", size = 16.sp, color = Theme.muted)
            }
        }
        model.playerPage -> PlayerPage()
        else -> when (model.tab) {
            Tab.Quick -> QuickView()
            Tab.Live -> LiveView()
            Tab.Movies -> MoviesView()
            Tab.Series -> SeriesView()
            Tab.Downloads -> DownloadsView()
        }
    }
}

/** Side margin of the tabs' content. */
val PAGE_PADDING = 14.dp

/** Logo, what's playing, Reload and Settings; the search under them. */
@Composable
private fun HeaderView() {
    val model = App.model
    Column(
        Modifier.fillMaxWidth().background(Theme.bg).padding(start = PAGE_PADDING, end = PAGE_PADDING, top = 4.dp, bottom = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Image(
                painterResource(R.drawable.logo), "UniTV",
                Modifier.height(26.dp).pressable { model.tab = Tab.Quick },
            )
            HeaderStatus(Modifier.weight(1f).padding(start = 4.dp))
            if (model.loading) CircularProgressIndicator(color = Theme.accent, modifier = Modifier.size(20.dp), strokeWidth = 2.dp)
            AppButton(kind = ButtonKind.Ghost, icon = Icons.Filled.Refresh, enabled = !model.loading && model.settings.hasCredentials, description = "Reload") {
                model.reload(force = true)
            }
            AppButton(kind = ButtonKind.Ghost, icon = Icons.Filled.Tune, description = "Settings") { model.showSettings = true }
        }
        SearchField(Modifier.fillMaxWidth())
    }
}

/** The label under the tab bar's icon. */
val Tab.shortLabel: String get() = if (this == Tab.Quick) "Quick" else label

/** The five tabs along the bottom, icon over a short label. */
@Composable
private fun TabBar() {
    val model = App.model
    val haptic = LocalHapticFeedback.current
    Column(Modifier.fillMaxWidth().background(Theme.surface)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(Theme.line))
        Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 4.dp)) {
            for (tab in Tab.entries) {
                val on = model.tab == tab && !model.playerPage
                val color = if (on) Theme.accent else Theme.muted
                Column(
                    Modifier
                        .weight(1f)
                        .height(56.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .pressable {
                            if (model.tab != tab) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            model.tab = tab
                            model.playerPage = false
                        }
                        .semantics { contentDescription = tab.label; selected = on },
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
                ) {
                    Box(
                        Modifier.size(width = 52.dp, height = 28.dp).clip(RoundedCornerShape(14.dp))
                            .background(if (on) Theme.accentSoft else androidx.compose.ui.graphics.Color.Transparent),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(tab.icon(on), null, tint = color, modifier = Modifier.size(21.dp))
                    }
                    Text(tab.shortLabel, color = color, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, softWrap = false)
                }
            }
        }
    }
}

@Composable
private fun SearchField(modifier: Modifier) {
    val model = App.model
    val c = model.catalog
    val hint = when {
        c == null -> "Search"
        else -> when (model.tab) {
            Tab.Quick -> "Search quick access"
            Tab.Live -> "Search ${group(c.live.size)} channels"
            Tab.Movies -> "Search ${group(c.movies.size)} movies"
            Tab.Series -> "Search ${group(c.series.size)} series"
            Tab.Downloads -> "Search downloads"
        }
    }
    val text = model.search[model.tab] ?: ""
    val set = { v: String ->
        model.search[model.tab] = v
        model.playerPage = false
    }
    Row(
        modifier
            .height(44.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(Theme.surface)
            .border(1.dp, Theme.lineStrong, RoundedCornerShape(10.dp))
            .padding(start = 12.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Icon(Icons.Filled.Search, null, tint = Theme.muted, modifier = Modifier.size(20.dp))
        Box(Modifier.weight(1f)) {
            if (text.isEmpty()) T(hint, size = 16.sp, color = Theme.muted, lines = 1)
            BasicTextField(
                text, set, singleLine = true,
                textStyle = TextStyle(color = Theme.text, fontSize = 16.sp),
                cursorBrush = SolidColor(Theme.accent),
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Text),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (text.isNotEmpty()) {
            Box(Modifier.size(36.dp).pressable { set("") }, contentAlignment = Alignment.Center) {
                Icon(Icons.Filled.Cancel, "Clear", tint = Theme.muted, modifier = Modifier.size(20.dp))
            }
        }
    }
}

/** "Playing <name>" (tap to see it), or the connection status. */
@Composable
private fun HeaderStatus(modifier: Modifier) {
    val model = App.model
    val now = model.now
    when {
        model.reconnecting -> T("Disconnected. Trying again…", size = 12.sp, color = Theme.live, lines = 1, modifier = modifier)
        now != null && !now.preview -> Text(
            buildAnnotatedString {
                withStyle(SpanStyle(color = Theme.muted)) { append("Playing ") }
                withStyle(SpanStyle(color = Theme.text, fontWeight = FontWeight.Bold)) { append(now.title) }
            },
            fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
            modifier = modifier.pressable { if (model.tab != Tab.Quick) model.playerPage = true },
        )
        else -> T(model.status, size = 12.sp, color = Theme.muted, lines = 1, modifier = modifier)
    }
}
