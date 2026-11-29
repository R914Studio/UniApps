package com.r914studio.unitv

// Colors and shared controls of the app's look: dark grays with a green
// accent. Port of the iPad app's Theme.swift.

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.StarOutline
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import kotlin.math.roundToInt

object Theme {
    val bg = Color(0xFF0E0F12)
    /** Header and side panels. */
    val surface = Color(0xFF121419)
    /** Cards: the player, lists, dialogs. */
    val card = Color(0xFF16181D)
    val raised = Color(0xFF1F2229)
    val line = Color(0xFF22252C)
    val lineStrong = Color(0xFF2A2E37)
    val lineStronger = Color(0xFF3A3F4A)
    val text = Color(0xFFECEEF2)
    val muted = Color(0xFF9AA1AE)
    val disabled = Color(0xFF5A606C)
    /** The green accent (UniApps leaf green). */
    val accent = Color(0xFF3FA57A)
    val accentHover = Color(0xFF5BC093)
    /** Dark green fill for selected chips, tabs and rows. */
    val accentSoft = Color(0xFF12301F)
    val selectedLine = Color(0xFF23573C)
    val live = Color(0xFFD92D33)
    val hero = Color(0xFF18141C)

    /** Muted tile colors for channel initials and posters still loading. */
    private val placeholders = listOf(
        Color(0xFF1F3A2C), Color(0xFF223048), Color(0xFF3A3322), Color(0xFF203A34),
        Color(0xFF3E2626), Color(0xFF24402F), Color(0xFF2E3824),
    )

    /** A placeholder color that stays the same for the same `seed`. */
    fun placeholder(seed: String): Color = placeholders[(fnv64(seed) % placeholders.size.toULong()).toInt()]
}

/** Smallest comfortable touch target. */
val touchSize: Dp = 44.dp

/** Dims a little and shrinks while pressed (the iPad's PressStyle). */
@OptIn(ExperimentalFoundationApi::class)
fun Modifier.pressable(
    enabled: Boolean = true,
    onLongClick: (() -> Unit)? = null,
    onDoubleClick: (() -> Unit)? = null,
    onClick: () -> Unit,
): Modifier = this.then(Modifier.composedPress(enabled, onLongClick, onDoubleClick, onClick))

@OptIn(ExperimentalFoundationApi::class)
private fun Modifier.composedPress(
    enabled: Boolean, onLongClick: (() -> Unit)?, onDoubleClick: (() -> Unit)?, onClick: () -> Unit,
): Modifier = composed {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    this
        .graphicsLayer {
            val s = if (pressed) 0.97f else 1f
            scaleX = s
            scaleY = s
            alpha = if (pressed) 0.7f else 1f
        }
        .combinedClickable(
            interactionSource = source, indication = null, enabled = enabled,
            onLongClick = onLongClick, onDoubleClick = onDoubleClick, onClick = onClick,
        )
}

enum class ButtonKind { Outline, Soft, Ghost }

/** Rounded button: dark with a border (Outline), lighter fill (Soft), or only its icon (Ghost). No label = square icon button. */
@Composable
fun AppButton(
    modifier: Modifier = Modifier,
    kind: ButtonKind = ButtonKind.Outline,
    icon: ImageVector? = null,
    label: String = "",
    trailingIcon: ImageVector? = null,
    height: Dp = touchSize,
    enabled: Boolean = true,
    description: String? = null,
    onClick: () -> Unit,
) {
    val radius = if (height < 40.dp) 8.dp else 10.dp
    val shape = RoundedCornerShape(radius)
    val color = if (enabled) Theme.text else Theme.disabled
    Row(
        modifier
            .defaultMinSize(minWidth = height, minHeight = height)
            .height(height)
            .clip(shape)
            .background(
                when (kind) {
                    ButtonKind.Soft -> Theme.raised
                    ButtonKind.Outline -> Theme.card
                    ButtonKind.Ghost -> Color.Transparent
                }
            )
            .then(if (kind == ButtonKind.Outline) Modifier.border(1.dp, Theme.lineStrong, shape) else Modifier)
            .pressable(enabled = enabled, onClick = onClick)
            .padding(horizontal = if (label.isEmpty()) 0.dp else 14.dp),
        horizontalArrangement = Arrangement.spacedBy(7.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) Icon(icon, description ?: label.ifEmpty { null }, tint = color, modifier = Modifier.size(19.dp))
        if (label.isNotEmpty()) {
            Text(label, color = color, fontSize = if (height < 40.dp) 13.sp else 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, softWrap = false)
        }
        if (trailingIcon != null) Icon(trailingIcon, null, tint = color, modifier = Modifier.size(19.dp))
    }
}

/** A filled green button (Watch, Play, Resume). */
@Composable
fun AccentButton(
    label: String,
    modifier: Modifier = Modifier,
    icon: ImageVector? = Icons.Filled.PlayArrow,
    height: Dp = 48.dp,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val color = if (enabled) Theme.bg else Theme.disabled
    Row(
        modifier
            .height(height)
            .clip(RoundedCornerShape(10.dp))
            .background(if (enabled) Theme.accent else Theme.raised)
            .pressable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 22.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) Icon(icon, null, tint = color, modifier = Modifier.size(20.dp))
        Text(label, color = color, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** A pill to pick a filter (categories, seasons); green while `on`. */
@Composable
fun Chip(label: String, on: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(50)
    Box(
        Modifier
            .height(40.dp)
            .clip(shape)
            .background(if (on) Theme.accentSoft else Theme.card)
            .border(1.dp, if (on) Theme.selectedLine else Theme.lineStrong, shape)
            .pressable(onClick = onClick)
            .padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = if (on) Theme.accent else Theme.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
    }
}

/** A small rounded label, e.g. "★ 7.8", "NEW EP", "LIVE". */
@Composable
fun Badge(text: String, modifier: Modifier = Modifier, fill: Color = Color.Black.copy(alpha = 0.85f), color: Color = Color.White) {
    Text(
        text, color = color, fontSize = 11.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis,
        modifier = modifier.background(fill, RoundedCornerShape(5.dp)).padding(horizontal = 7.dp, vertical = 3.dp),
    )
}

/** A thin progress bar: green up to `fraction`. */
@Composable
fun ProgressLine(fraction: Double, modifier: Modifier = Modifier, height: Dp = 3.dp) {
    Box(modifier.fillMaxWidth().height(height).clip(CircleShape).background(Theme.lineStrong)) {
        Box(Modifier.fillMaxHeight().fillMaxWidth(fraction.coerceIn(0.0, 1.0).toFloat()).clip(CircleShape).background(Theme.accent))
    }
}

/** A star toggle (favourite). */
@Composable
fun StarButton(on: Boolean, modifier: Modifier = Modifier, size: Dp = touchSize, onClick: () -> Unit) {
    val haptic = LocalHapticFeedback.current
    Box(
        modifier.size(size).pressable {
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
            onClick()
        },
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            if (on) Icons.Filled.Star else Icons.Outlined.StarOutline,
            if (on) "Remove from favourites" else "Add to favourites",
            tint = if (on) Theme.accent else Theme.muted, modifier = Modifier.size(22.dp),
        )
    }
}

/** A section title with an optional count pill after it. */
@Composable
fun SectionTitle(title: String, count: Int? = null) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, color = Theme.text, fontSize = 21.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (count != null) {
            Text(
                group(count), color = Theme.muted, fontSize = 12.sp, fontWeight = FontWeight.SemiBold,
                modifier = Modifier.background(Theme.raised, CircleShape).padding(horizontal = 9.dp, vertical = 3.dp),
            )
        }
    }
}

/** Plain text in the app's style. */
@Composable
fun T(
    text: String,
    size: TextUnit = 15.sp,
    color: Color = Theme.text,
    weight: FontWeight = FontWeight.Normal,
    lines: Int = Int.MAX_VALUE,
    modifier: Modifier = Modifier,
) = Text(text, modifier, color = color, fontSize = size, fontWeight = weight, maxLines = lines, overflow = TextOverflow.Ellipsis)

/** One entry of a long-press menu. */
data class MenuAction(val label: String, val destructive: Boolean = false, val action: () -> Unit)

/** A long-press menu (the iPad's context menu) around `content`. */
@Composable
fun ContextMenuBox(
    actions: () -> List<MenuAction>,
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    onDoubleClick: (() -> Unit)? = null,
    content: @Composable BoxScope.() -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val haptic = LocalHapticFeedback.current
    Box(
        modifier.pressable(
            onLongClick = {
                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                open = true
            },
            onDoubleClick = onDoubleClick,
            onClick = { onClick?.invoke() },
        )
    ) {
        content()
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, containerColor = Theme.raised) {
            for (a in actions()) {
                DropdownMenuItem(
                    text = { Text(a.label, color = if (a.destructive) Theme.live else Theme.text, fontSize = 15.sp) },
                    onClick = {
                        open = false
                        a.action()
                    },
                )
            }
        }
    }
}

/** Up to two letters for a channel tile: "MBC 1" -> "M1", "Al Jazeera" -> "AJ". */
fun initials(name: String): String =
    name.split(Regex("\\s+")).mapNotNull { w -> w.firstOrNull { it.isLetterOrDigit() } }.take(2).joinToString("").uppercase()

/** "1h 10m" or "42 min". */
fun formatMinutes(secs: Double): String {
    val m = (maxOf(secs, 0.0) / 60).roundToInt()
    return if (m >= 60) String.format(Locale.US, "%dh %02dm", m / 60, m % 60) else "$m min"
}

/** "m:ss" or "h:mm:ss". */
fun formatDuration(secs: Double): String {
    val t = maxOf(secs, 0.0).roundToInt()
    val h = t / 3600
    val m = t / 60 % 60
    val s = t % 60
    return if (h > 0) String.format(Locale.US, "%d:%02d:%02d", h, m, s) else String.format(Locale.US, "%d:%02d", m, s)
}

/** Local time of a Unix timestamp: "19:42". */
fun clock(t: Long): String = SimpleDateFormat("HH:mm", Locale.US).format(Date(t * 1000))

/** "Today", "Yesterday", "Tomorrow", or "Mon 17". */
fun dayLabel(t: Long): String {
    val c = Calendar.getInstance().apply { timeInMillis = t * 1000 }
    val today = Calendar.getInstance()
    fun dayNumber(x: Calendar) = x.get(Calendar.YEAR) * 1000 + x.get(Calendar.DAY_OF_YEAR)
    val diff = run {
        val a = Calendar.getInstance().apply { timeInMillis = t * 1000; set(Calendar.HOUR_OF_DAY, 12) }
        val b = Calendar.getInstance().apply { set(Calendar.HOUR_OF_DAY, 12) }
        ((a.timeInMillis - b.timeInMillis) / 86_400_000.0).roundToInt()
    }
    return when {
        dayNumber(c) == dayNumber(today) -> "Today"
        diff == -1 -> "Yesterday"
        diff == 1 -> "Tomorrow"
        else -> SimpleDateFormat("EEE d", Locale.US).format(Date(t * 1000))
    }
}
