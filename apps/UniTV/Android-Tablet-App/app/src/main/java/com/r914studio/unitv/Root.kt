package com.r914studio.unitv

// The app's frame: header (logo, tabs, search, what's playing, Reload,
// Settings), the tab's page, and full screen over everything. Port of the
// iPad app's UNITVApp.swift.

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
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

    if (model.inPip) {
        // Picture-in-picture: only the video.
        Box(Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.Black)) {
            PlayerSurface(Modifier.fillMaxSize(), fullscreen = true)
        }
        return
    }
    Box(Modifier.fillMaxSize().background(Theme.bg)) {
        BoxWithConstraints(Modifier.fillMaxSize().safeDrawingPadding()) {
            val wide = maxWidth > 1100.dp
            Column(Modifier.fillMaxSize()) {
                HeaderView(wide)
                Box(Modifier.fillMaxWidth().height(1.dp).background(Theme.line))
                Box(Modifier.fillMaxSize().padding(start = 22.dp, end = 22.dp, top = 18.dp)) { Content() }
            }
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
                T(if (model.loading) "Loading your lists…" else "Connect in Settings to see your lists.", size = 18.sp, color = Theme.muted)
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

/** Logo, tabs, search, what's playing, Reload and Settings. On narrow screens (portrait) the search moves to a second row. */
@Composable
private fun HeaderView(wide: Boolean) {
    val model = App.model
    Column(
        Modifier.fillMaxWidth().background(Theme.bg).padding(horizontal = 22.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Image(
                painterResource(R.drawable.logo), "UniTV",
                Modifier.height(34.dp).pressable { model.tab = Tab.Quick },
            )
            TabBar(wide)
            // The search takes the room left (at most 460), the status sits at the right.
            Box(Modifier.weight(1f)) { if (wide) SearchField(Modifier.widthIn(max = 460.dp).fillMaxWidth()) }
            HeaderStatus(Modifier.widthIn(max = 260.dp))
            if (model.loading) CircularProgressIndicator(color = Theme.accent, modifier = Modifier.size(22.dp), strokeWidth = 2.dp)
            AppButton(icon = Icons.Filled.Refresh, label = if (wide) "Reload" else "", enabled = !model.loading && model.settings.hasCredentials, description = "Reload") {
                model.reload(force = true)
            }
            AppButton(icon = Icons.Filled.Tune, description = "Settings") { model.showSettings = true }
        }
        if (!wide) SearchField(Modifier.fillMaxWidth())
    }
}

@Composable
private fun TabBar(wide: Boolean) {
    val model = App.model
    val haptic = LocalHapticFeedback.current
    Row(
        Modifier
            .clip(RoundedCornerShape(12.dp))
            .background(Theme.surface)
            .border(1.dp, Theme.lineStrong, RoundedCornerShape(12.dp))
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for (tab in Tab.entries) {
            val on = model.tab == tab && !model.playerPage
            val color = if (on) Theme.accent else Theme.muted
            Row(
                Modifier
                    .height(44.dp)
                    .clip(RoundedCornerShape(9.dp))
                    .background(if (on) Theme.accentSoft else androidx.compose.ui.graphics.Color.Transparent)
                    .pressable {
                        if (model.tab != tab) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        model.tab = tab
                        model.playerPage = false
                    }
                    .padding(horizontal = if (wide) 16.dp else 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(tab.icon(on), null, tint = color, modifier = Modifier.size(19.dp))
                Text(tab.label, color = color, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, softWrap = false)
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
            .height(48.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(Theme.surface)
            .border(1.dp, Theme.lineStrong, RoundedCornerShape(10.dp))
            .padding(start = 14.dp, end = 4.dp),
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
        model.reconnecting -> T("Disconnected. Trying again…", size = 13.sp, color = Theme.live, lines = 1, modifier = modifier)
        now != null && !now.preview -> Text(
            buildAnnotatedString {
                withStyle(SpanStyle(color = Theme.muted)) { append("Playing ") }
                withStyle(SpanStyle(color = Theme.text, fontWeight = FontWeight.Bold)) { append(now.title) }
            },
            fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
            modifier = modifier.pressable { if (model.tab != Tab.Quick) model.playerPage = true },
        )
        else -> T(model.status, size = 13.sp, color = Theme.muted, lines = 1, modifier = modifier)
    }
}
