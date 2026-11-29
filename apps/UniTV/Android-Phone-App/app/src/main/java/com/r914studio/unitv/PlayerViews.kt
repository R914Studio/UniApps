package com.r914studio.unitv

// The player card (video, seek row, controls), the full player page, the
// small player for Continue watching, full screen, and the Picture panel.
// Port of the iPhone app's PlayerViews.swift and PictureView.swift.

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.VolumeOff
import androidx.compose.material.icons.automirrored.filled.VolumeUp
import androidx.compose.material.icons.filled.AutoFixHigh
import androidx.compose.material.icons.filled.Forward30
import androidx.compose.material.icons.filled.Fullscreen
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PictureInPictureAlt
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Replay30
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlin.math.abs
import kotlin.math.roundToInt

/** Height of the rows under the video (phone: a seek row and one row of buttons). */
val controlsHeight: Dp = (10 + 32 + 6 + 48 + 10).dp

@Composable
fun PlayerCard(modifier: Modifier = Modifier, idle: String = "Pick a channel below") {
    val model = App.model
    val player = model.player
    Column(
        modifier
            .clip(RoundedCornerShape(14.dp))
            .background(Theme.card)
            .border(1.dp, Theme.line, RoundedCornerShape(14.dp)),
    ) {
        Box(
            Modifier.weight(1f).fillMaxWidth().clip(RoundedCornerShape(topStart = 13.dp, topEnd = 13.dp)).background(Color.Black),
        ) {
            if (player.isPlaying || model.reconnecting) {
                PlayerSurface(Modifier.fillMaxSize())
            } else {
                T(idle, size = 17.sp, color = Theme.muted, modifier = Modifier.align(Alignment.Center))
            }
            if (model.reconnecting) T("Reconnecting…", size = 17.sp, color = Theme.muted, modifier = Modifier.align(Alignment.Center))
            // Double-tap for full screen; swipe up for full screen, sideways to change channel.
            Box(Modifier.fillMaxSize().videoGestures(fullscreenOnUp = true))
            VideoBadges(Modifier.padding(10.dp))
        }
        Column(Modifier.padding(start = 10.dp, end = 10.dp, top = 10.dp, bottom = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            SeekRow()
            ControlRow()
        }
    }
}

/** Double-tap: full screen. Swipe up: full screen; sideways: next / previous channel. */
private fun Modifier.videoGestures(fullscreenOnUp: Boolean): Modifier = this
    .pointerInput(Unit) { detectTapGestures(onDoubleTap = { App.model.fullscreen = true }) }
    .pointerInput(Unit) {
        var total = Offset.Zero
        detectDragGestures(
            onDragStart = { total = Offset.Zero },
            onDrag = { _, d -> total += d },
            onDragEnd = {
                val model = App.model
                val dx = total.x / density
                val dy = total.y / density
                if (fullscreenOnUp && dy < -80 && abs(dx) < 80) {
                    model.fullscreen = true
                } else if (abs(dx) > 100 && abs(dy) < 80 && !model.player.isVod && model.player.isPlaying) {
                    model.switchChannel(if (dx < 0) 1 else -1)
                }
            },
        )
    }

/** LIVE (or how far behind) / PAUSED, and the name, over the video. */
@Composable
fun VideoBadges(modifier: Modifier = Modifier) {
    val model = App.model
    val player = model.player
    val now = model.now ?: return
    if (!player.isPlaying) return
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        val tl = player.timeline
        if (tl != null && tl.paused) {
            Badge("PAUSED", fill = Color.Black)
        } else if (!player.isVod) {
            val behind = tl?.let { maxOf(it.end - it.pos, 0.0) } ?: 0.0
            if (behind < LIVE_SLACK_SECS) Badge("● LIVE", fill = Theme.live) else Badge("−${formatDuration(behind)}", fill = Color.Black)
        }
        Badge(now.title, Modifier.weight(1f, fill = false), fill = Color.Black, color = Theme.text)
        ResolutionBadge()
    }
}

/** The picture's size ("1080p · 50 fps"). */
@Composable
fun ResolutionBadge() {
    val info = App.model.player.videoInfo ?: return
    Badge(info, fill = Color.Black.copy(alpha = 0.85f), color = Theme.muted)
}

/** Live: how far behind, the buffer track, GO LIVE. Movies: time played, the track, time left. */
@Composable
fun SeekRow() {
    val model = App.model
    val player = model.player
    var dragging by remember { mutableStateOf<Double?>(null) }
    Row(Modifier.fillMaxWidth().height(32.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        val tl = player.timeline
        if (tl != null) {
            if (player.isVod) {
                T(formatDuration(dragging ?: tl.pos), size = 12.sp, color = Theme.muted, modifier = Modifier.width(58.dp))
                SeekTrack(tl.pos, 0.0, maxOf(tl.end, 1.0), dragging, { dragging = it }, Modifier.weight(1f))
                T("−${formatDuration(tl.end - (dragging ?: tl.pos))}", size = 12.sp, color = Theme.muted, modifier = Modifier.width(64.dp))
            } else {
                val behind = tl.end - (dragging ?: tl.pos)
                T(if (behind < LIVE_SLACK_SECS) "Live" else "−${formatDuration(behind)}", size = 12.sp, color = Theme.muted, modifier = Modifier.width(58.dp))
                SeekTrack(tl.pos, tl.start, maxOf(tl.end, tl.start + 1), dragging, { dragging = it }, Modifier.weight(1f))
                AppButton(label = "GO LIVE", height = 32.dp, enabled = tl.end - tl.pos >= LIVE_SLACK_SECS || tl.paused) { model.goLive() }
            }
        } else {
            T(if (player.isVod) "0:00" else "Live", size = 12.sp, color = Theme.disabled, modifier = Modifier.width(58.dp))
            Box(Modifier.weight(1f).height(4.dp).clip(CircleShape).background(Theme.lineStrong))
            if (!player.isVod) AppButton(label = "GO LIVE", height = 32.dp, enabled = false) {}
        }
    }
}

/** A thin track with a big touch area: drag or tap to seek. */
@Composable
private fun SeekTrack(value: Double, lo: Double, hi: Double, dragging: Double?, setDragging: (Double?) -> Unit, modifier: Modifier) {
    val model = App.model
    BoxWithConstraints(
        modifier.fillMaxHeight()
            .pointerInput(lo, hi) {
                detectTapGestures { o -> model.seek(lo + (o.x / size.width).coerceIn(0f, 1f) * (hi - lo)) }
            }
            .pointerInput(lo, hi) {
                var last: Double? = null
                detectDragGestures(
                    onDragStart = { o -> last = lo + (o.x / size.width).coerceIn(0f, 1f) * (hi - lo); setDragging(last) },
                    onDrag = { change, _ ->
                        last = lo + (change.position.x / size.width).coerceIn(0f, 1f) * (hi - lo)
                        setDragging(last)
                    },
                    onDragEnd = {
                        last?.let { model.seek(it) }
                        setDragging(null)
                    },
                    onDragCancel = { setDragging(null) },
                )
            },
        contentAlignment = Alignment.CenterStart,
    ) {
        val frac = (((dragging ?: value) - lo) / maxOf(hi - lo, 1.0)).coerceIn(0.0, 1.0).toFloat()
        val knob = if (dragging == null) 16.dp else 22.dp
        Box(Modifier.fillMaxWidth().height(4.dp).clip(CircleShape).background(Theme.lineStrong))
        Box(Modifier.fillMaxWidth(frac).height(4.dp).clip(CircleShape).background(Theme.accent))
        Box(Modifier.offset(x = maxWidth * frac - knob / 2).size(knob).clip(CircleShape).background(Color.White))
    }
}

/**
 * Rewind, play/pause, forward, previous/next; picture, picture-in-picture, full screen.
 * Upright on the phone there is no room for Stop and the volume slider (the
 * phone's own buttons set the volume); full screen, sideways, has them.
 */
@Composable
fun ControlRow(fullscreen: Boolean = false) {
    val model = App.model
    val player = model.player
    val tl = player.timeline
    val canSeek = tl != null
    val size = if (fullscreen) touchSize else 38.dp
    val kind = if (fullscreen) ButtonKind.Soft else ButtonKind.Ghost
    val play = if (fullscreen) 56.dp else 48.dp
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (fullscreen) 8.dp else 2.dp)) {
        AppButton(kind = kind, icon = Icons.Filled.Replay30, height = size, enabled = canSeek, description = "Rewind 30 seconds") {
            tl?.let { model.seek(it.pos - SKIP_SECS) }
        }
        Box(
            Modifier.size(play).clip(CircleShape).background(if (canSeek) Theme.accent else Theme.raised)
                .pressable(enabled = canSeek) { model.togglePause() },
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                if (tl?.paused ?: true) Icons.Filled.PlayArrow else Icons.Filled.Pause,
                if (tl?.paused ?: true) "Play" else "Pause",
                tint = if (canSeek) Theme.bg else Theme.disabled, modifier = Modifier.size(if (fullscreen) 28.dp else 25.dp),
            )
        }
        AppButton(kind = kind, icon = Icons.Filled.Forward30, height = size, enabled = canSeek, description = "Forward 30 seconds") {
            tl?.let { model.seek(it.pos + SKIP_SECS) }
        }
        if (fullscreen) {
            AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.Stop, enabled = player.isPlaying || model.reconnecting, description = "Stop") { model.stop() }
        }
        StepButtons(kind, size)
        Spacer(Modifier.weight(1f))
        if (fullscreen) VolumeControls(sliderWidth = 140.dp)
        PictureButton(fullscreen, size)
        // Upright there is no room for it; swiping home while something plays opens picture-in-picture anyway.
        if (fullscreen) {
            AppButton(kind = ButtonKind.Ghost, icon = Icons.Filled.PictureInPictureAlt, height = size, enabled = player.isPlaying, description = "Picture in picture") {
                model.enterPip?.invoke()
            }
        }
        // In full screen the same button leaves it.
        AppButton(
            kind = ButtonKind.Ghost, icon = if (model.fullscreen) Icons.Filled.FullscreenExit else Icons.Filled.Fullscreen, height = size,
            enabled = player.isPlaying || model.fullscreen, description = if (model.fullscreen) "Exit full screen" else "Full screen",
        ) { model.fullscreen = !model.fullscreen }
    }
}

/** Previous / next channel, movie or episode, depending on what plays. */
@Composable
private fun StepButtons(kind: ButtonKind, size: Dp) {
    val model = App.model
    when (model.now?.media) {
        is Media.Episode -> {
            val prev = model.episodeStep(-1)
            val next = model.episodeStep(1)
            AppButton(kind = kind, icon = Icons.Filled.SkipPrevious, height = size, enabled = prev != null, description = "Previous episode") {
                prev?.let { model.playEpisode(it.first, it.second) }
            }
            AppButton(kind = kind, icon = Icons.Filled.SkipNext, height = size, enabled = next != null, description = "Next episode") {
                next?.let { model.playEpisode(it.first, it.second) }
            }
        }
        is Media.Movie -> {
            val prev = model.movieStep(-1)
            val next = model.movieStep(1)
            AppButton(kind = kind, icon = Icons.Filled.SkipPrevious, height = size, enabled = prev != null, description = "Previous movie") {
                prev?.let { model.playMovie(it.id) }
            }
            AppButton(kind = kind, icon = Icons.Filled.SkipNext, height = size, enabled = next != null, description = "Next movie") {
                next?.let { model.playMovie(it.id) }
            }
        }
        is Media.Live, Media.Custom -> {
            AppButton(kind = kind, icon = Icons.Filled.SkipPrevious, height = size, description = "Previous channel") { model.switchChannel(-1) }
            AppButton(kind = kind, icon = Icons.Filled.SkipNext, height = size, description = "Next channel") { model.switchChannel(1) }
        }
        else -> {}
    }
}

/** Mute button and volume slider. */
@Composable
fun VolumeControls(sliderWidth: Dp? = null) {
    val model = App.model
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        AppButton(
            kind = ButtonKind.Ghost, icon = if (model.settings.muted) Icons.AutoMirrored.Filled.VolumeOff else Icons.AutoMirrored.Filled.VolumeUp,
            description = if (model.settings.muted) "Unmute" else "Mute",
        ) { model.toggleMute() }
        Slider(
            value = model.settings.volume.toFloat(), onValueChange = { model.setVolume(it.toDouble()) }, valueRange = 0f..100f,
            colors = sliderColors(),
            modifier = if (sliderWidth != null) Modifier.width(sliderWidth) else Modifier.weight(1f),
        )
    }
}

@Composable
fun sliderColors() = SliderDefaults.colors(
    thumbColor = Color.White, activeTrackColor = Theme.accent, inactiveTrackColor = Theme.lineStrong,
    activeTickColor = Color.Transparent, inactiveTickColor = Color.Transparent,
)

/** The big player over the Live, Movies or Series tab. */
@Composable
fun PlayerPage() {
    val model = App.model
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            AppButton(icon = Icons.AutoMirrored.Filled.ArrowBack, label = "Back") {
                model.playerPage = false
            }
            model.now?.let { now ->
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                        T(now.title, size = 17.sp, weight = FontWeight.Bold, lines = 1, modifier = Modifier.weight(1f, fill = false))
                        ResolutionBadge()
                    }
                    if (now.subtitle.isNotEmpty()) T(now.subtitle, size = 13.sp, color = Theme.muted, lines = 1)
                }
            }
        }
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val h = minOf(maxHeight, maxWidth * 9 / 16 + controlsHeight)
            PlayerCard(Modifier.fillMaxWidth().height(h), idle = "Loading…")
        }
    }
}

/** The movie or episode playing, shown small: play/pause in the middle, progress at the bottom, tap the video to open the big player. */
@Composable
fun MiniPlayer(modifier: Modifier = Modifier, radius: Dp = 10.dp) {
    val model = App.model
    val tl = model.player.timeline
    Column(modifier) {
        Box(Modifier.weight(1f).fillMaxWidth().clip(RoundedCornerShape(topStart = radius, topEnd = radius))) {
            PlayerSurface(Modifier.fillMaxSize())
            Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { model.playerPage = true } })
            Box(
                Modifier.align(Alignment.Center).size(54.dp).clip(CircleShape).background(Theme.accent).pressable { model.togglePause() },
                contentAlignment = Alignment.Center,
            ) {
                Icon(if (tl?.paused == true) Icons.Filled.PlayArrow else Icons.Filled.Pause, null, tint = Theme.bg, modifier = Modifier.size(26.dp))
            }
        }
        ProgressLine(tl?.let { it.pos / maxOf(it.end, 1.0) } ?: 0.0, height = 4.dp)
    }
}

/** Full screen: only the video; tap to show or hide the controls. */
@Composable
fun FullscreenPlayer() {
    val model = App.model
    var controls by remember { mutableStateOf(true) }
    var shown by remember { mutableIntStateOf(0) }
    // The controls hide after 4 seconds (not while the Picture panel is open).
    LaunchedEffect(controls, shown, model.pictureOpen) {
        if (controls && !model.pictureOpen) {
            delay(4000)
            controls = false
        }
    }
    val show = { on: Boolean ->
        controls = on
        shown++
    }
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        PlayerSurface(Modifier.fillMaxSize(), fullscreen = true)
        // Over the video: tap shows or hides the controls.
        Box(
            Modifier.fillMaxSize()
            .pointerInput(Unit) { detectTapGestures { show(!controls) } }
            .pointerInput(Unit) {
                var total = Offset.Zero
                detectDragGestures(
                    onDragStart = { total = Offset.Zero },
                    onDrag = { _, d -> total += d },
                    onDragEnd = {
                        // Swipe down to leave full screen; left / right to change channel.
                        val dx = total.x / density
                        val dy = total.y / density
                        if (dy > 120 && abs(dx) < 80) model.fullscreen = false
                        else if (!model.player.isVod && abs(dx) > 120) model.switchChannel(if (dx < 0) 1 else -1)
                    },
                )
            },
        )
        AnimatedVisibility(
            controls, Modifier.align(Alignment.BottomCenter),
            enter = slideInVertically(tween(200)) { it } + fadeIn(tween(200)),
            exit = slideOutVertically(tween(200)) { it } + fadeOut(tween(200)),
        ) {
            Column(
                Modifier
                    .padding(start = 20.dp, end = 20.dp, bottom = 16.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(Theme.card.copy(alpha = 0.94f))
                    // Touching the controls keeps them up a little longer.
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) { show(true) }
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    AppButton(kind = ButtonKind.Soft, icon = Icons.Filled.KeyboardArrowDown, label = "Back", description = "Back to the app") {
                        model.fullscreen = false
                    }
                    model.now?.let { now ->
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                                T(now.title, size = 17.sp, weight = FontWeight.SemiBold, lines = 1, modifier = Modifier.weight(1f, fill = false))
                                ResolutionBadge()
                            }
                            if (now.subtitle.isNotEmpty()) T(now.subtitle, size = 13.sp, color = Theme.muted, lines = 1)
                        }
                    }
                }
                SeekRow()
                ControlRow(fullscreen = true)
            }
        }
    }
}

// MARK: - Picture panel

/** The ✦ button that opens the Picture panel (a sheet from the bottom on the phone). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PictureButton(fullscreen: Boolean, size: Dp = touchSize) {
    val model = App.model
    AppButton(kind = ButtonKind.Ghost, icon = Icons.Filled.AutoFixHigh, height = size, description = "Picture: sharpness, brightness…") {
        model.pictureOpen = !model.pictureOpen
    }
    if (model.pictureOpen && model.fullscreen == fullscreen) {
        ModalBottomSheet(
            onDismissRequest = { model.pictureOpen = false },
            containerColor = Theme.card,
        ) {
            Column(Modifier.verticalScroll(rememberScrollState())) { PicturePanel() }
        }
    }
}

/** AI-free picture settings, one set for everything that plays. Changes show at once. */
@Composable
fun PicturePanel() {
    val model = App.model
    val p = model.settings.picture
    val set = { np: Picture -> model.settings = model.settings.copy(picture = np) }
    Column(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            T("Picture", size = 19.sp, weight = FontWeight.Bold)
            Spacer(Modifier.weight(1f))
            val changed = p != Picture()
            T(
                "Reset", size = 14.sp, weight = FontWeight.SemiBold, color = if (changed) Theme.accent else Theme.disabled,
                modifier = Modifier.pressable(enabled = changed) { set(Picture()) }.padding(6.dp),
            )
        }
        T("Applies to everything you watch.", size = 13.sp, color = Theme.muted, modifier = Modifier.padding(bottom = 8.dp))
        SwitchRow("Deband", "Smooths the stripes compressed streams show in skies and dark scenes.", p.deband) { set(p.copy(deband = it)) }
        SwitchRow("Sharper scaling", "High-quality filters for resizing the picture to the screen.", p.hqScaling) { set(p.copy(hqScaling = it)) }
        SwitchRow("Smooth motion", "Matches the video to the screen's refresh rate and blends frames, for smoother pans and sports.", p.smoothMotion) {
            set(p.copy(smoothMotion = it))
        }
        Box(Modifier.fillMaxWidth().padding(vertical = 8.dp).height(1.dp).background(Theme.line))
        SliderRow("Sharpness", p.sharpness, 0.0, 100.0) { set(p.copy(sharpness = it)) }
        SliderRow("Brightness", p.brightness, -50.0, 50.0) { set(p.copy(brightness = it)) }
        SliderRow("Contrast", p.contrast, -50.0, 50.0) { set(p.copy(contrast = it)) }
        SliderRow("Saturation", p.saturation, -50.0, 50.0) { set(p.copy(saturation = it)) }
        SliderRow("Gamma", p.gamma, -50.0, 50.0) { set(p.copy(gamma = it)) }
        T(
            "Double-tap a slider's number to reset it. AI upscaling and HDR need an iPhone or iPad with a newer Apple chip, or a PC with an NVIDIA RTX card, and the Android version of the player has no deinterlacer, so those three are only in the other apps.",
            size = 12.sp, color = Theme.muted, modifier = Modifier.padding(top = 6.dp),
        )
    }
}

@Composable
private fun SwitchRow(title: String, detail: String, on: Boolean, set: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            T(title, size = 15.sp, weight = FontWeight.SemiBold)
            T(detail, size = 12.sp, color = Theme.muted)
        }
        Switch(
            on, set, Modifier.padding(start = 12.dp),
            colors = SwitchDefaults.colors(checkedTrackColor = Theme.accent, checkedThumbColor = Color.White, uncheckedTrackColor = Theme.raised),
        )
    }
}

@Composable
private fun SliderRow(title: String, value: Double, lo: Double, hi: Double, set: (Double) -> Unit) {
    Row(Modifier.fillMaxWidth().height(40.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        T(title, size = 14.sp, modifier = Modifier.width(88.dp))
        Slider(
            value.toFloat(), { set(it.roundToInt().toDouble()) }, Modifier.weight(1f),
            valueRange = lo.toFloat()..hi.toFloat(), colors = sliderColors(),
        )
        val v = value.roundToInt()
        T(
            if (v == 0) "0" else if (lo < 0 && v > 0) "+$v" else "$v", size = 13.sp, color = Theme.muted,
            modifier = Modifier.width(38.dp).pointerInput(Unit) { detectTapGestures(onDoubleTap = { set(0.0) }) },
        )
    }
}
