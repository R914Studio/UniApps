package com.r914studio.unidown

// The link box: icon, text field and Paste / ✕, with the "Check link" button
// under them on the phone; plus the shared button styles. Port of the iPhone
// app's SearchBar.swift.

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

fun interStyle(size: TextUnit, weight: FontWeight = FontWeight.Normal, color: Color = Theme.text) =
    TextStyle(fontFamily = Theme.inter, fontSize = size, fontWeight = weight, color = color)

@Composable
fun SearchBar(model: AppModel) {
    val focus = remember { FocusRequester() }
    val focusManager = LocalFocusManager.current
    val clipboard = LocalClipboardManager.current
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(Theme.radius + 6.dp)
    val ring by animateColorAsState(Theme.accent.copy(alpha = if (focused) 0.15f else 0f), label = "ring")
    val outline by animateColorAsState(if (focused) Theme.accent.copy(alpha = 0.6f) else Theme.border, label = "outline")

    fun submit() {
        focusManager.clearFocus()  // close the keyboard once the link is submitted
        model.analyze(model.input)
    }

    Box(
        Modifier
            .fillMaxWidth()
            .border(8.dp, ring, RoundedCornerShape(Theme.radius + 10.dp))
            .padding(4.dp)
            .shadow(20.dp, shape, ambientColor = Color.Black.copy(alpha = 0.35f), spotColor = Color.Black.copy(alpha = 0.35f))
            .clip(shape)
            .background(Theme.panel)
            .border(1.dp, outline, shape)
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) { focus.requestFocus() }
            .padding(8.dp),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(
                Modifier.fillMaxWidth().padding(start = 12.dp, end = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                LinkIcon()
                Box(Modifier.weight(1f).heightIn(min = 48.dp).padding(horizontal = 4.dp), contentAlignment = Alignment.CenterStart) {
                    if (model.input.isEmpty()) {
                        Text("Paste a link…", style = interStyle(16.3.sp, color = Theme.faint), maxLines = 1)
                    }
                    BasicTextField(
                        value = model.input,
                        onValueChange = { new ->
                            val old = model.input
                            model.input = new
                            model.inputChanged(old, new)
                        },
                        singleLine = true,
                        textStyle = interStyle(16.3.sp),
                        cursorBrush = SolidColor(Theme.accent),
                        keyboardOptions = KeyboardOptions(
                            capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false,
                            keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go,
                        ),
                        keyboardActions = KeyboardActions(onGo = { submit() }),
                        modifier = Modifier
                            .fillMaxWidth()
                            .focusRequester(focus)
                            .onFocusChanged { focused = it.isFocused }
                            .semantics { contentDescription = "Webpage or media URL" },
                    )
                }
                if (model.input.isEmpty()) {
                    GhostButton("Paste") { model.paste(clipboard.getText()?.text) }
                } else {
                    GhostButton("✕", description = "Clear") {
                        model.clear()
                        focusManager.clearFocus()
                    }
                }
            }
            PrimaryButton(onClick = ::submit, modifier = Modifier.fillMaxWidth(), enabled = !model.isLoading, minHeight = 50.dp) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Check link", style = interStyle(16.sp, FontWeight.SemiBold, it), modifier = Modifier.alpha(if (model.isLoading) 0.8f else 1f))
                    if (model.isLoading) CircularProgressIndicator(color = Theme.accentBright, strokeWidth = 2.dp, modifier = Modifier.size(16.dp))
                }
            }
        }
    }
}

/** The SF Symbol "link", drawn: two rounded chain links at 45°. */
@Composable
private fun LinkIcon() {
    Canvas(Modifier.size(20.dp)) {
        val w = size.width
        val stroke = Stroke(w * 0.11f, cap = StrokeCap.Round)
        rotate(-45f) {
            val lw = w * 0.5f
            val lh = w * 0.28f
            drawRoundRect(Theme.muted, Offset(w * 0.02f, (w - lh) / 2), androidx.compose.ui.geometry.Size(lw, lh), androidx.compose.ui.geometry.CornerRadius(lh / 2), style = stroke)
            drawRoundRect(Theme.muted, Offset(w * 0.48f, (w - lh) / 2), androidx.compose.ui.geometry.Size(lw, lh), androidx.compose.ui.geometry.CornerRadius(lh / 2), style = stroke)
        }
    }
}

/** .ghost: transparent text button that lights up when pressed. */
@Composable
fun GhostButton(label: String, description: String? = null, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    Box(
        Modifier
            .defaultMinSize(44.dp, 44.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (pressed) Theme.panel2 else Color.Transparent)
            .clickable(interactionSource = source, indication = null, onClick = onClick)
            .padding(horizontal = 12.dp)
            .then(if (description != null) Modifier.semantics { contentDescription = description } else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, style = interStyle(14.4.sp, color = if (pressed) Theme.text else Theme.muted))
    }
}

/**
 * .primary: the UniView primary-action style. Raised green fill, gold outline
 * and gold.bright label; gold.deep while pressed. The content gets the label colour.
 */
@Composable
fun PrimaryButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    fill: Color = Theme.panel2,
    label: Color = Theme.accentBright,
    outline: Color? = Theme.accent,
    cornerRadius: Dp = 6.dp,
    padding: PaddingValues = PaddingValues(0.dp),
    minHeight: Dp = 52.dp,
    overlay: @Composable BoxScope.() -> Unit = {},
    content: @Composable RowScope.(Color) -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val scale by animateFloatAsState(if (pressed) 0.98f else 1f, label = "press")
    val shape = RoundedCornerShape(cornerRadius)
    Box(
        modifier
            .scale(scale)
            .alpha(if (enabled) 1f else 0.6f)
            .clip(shape)
            .background(if (pressed) Theme.accentDeep else fill)
            .border(1.dp, outline ?: Color.Transparent, shape)
            .clickable(enabled = enabled, interactionSource = source, indication = null, onClick = onClick)
            .heightIn(min = minHeight),
        contentAlignment = Alignment.Center,
    ) {
        Row(Modifier.padding(padding), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center) {
            content(if (pressed) Theme.text else label)
        }
        overlay()
    }
}
