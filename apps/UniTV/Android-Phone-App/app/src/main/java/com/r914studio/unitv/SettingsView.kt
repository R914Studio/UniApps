package com.r914studio.unitv

// Server login and stream format (saving reconnects), and adding a stream
// by its URL to Quick Access. Port of the iPad app's SettingsView.swift and
// AddStreamSheet.

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow

@Composable
private fun fieldColors() = OutlinedTextFieldDefaults.colors(
    focusedTextColor = Theme.text, unfocusedTextColor = Theme.text, focusedBorderColor = Theme.accent,
    unfocusedBorderColor = Theme.lineStrong, cursorColor = Theme.accent, focusedLabelColor = Theme.accent, unfocusedLabelColor = Theme.muted,
)

/** A dialog in the app's look: title, Cancel and the main action at the top, like an iPhone sheet. */
@Composable
private fun SheetDialog(
    title: String, action: String, actionEnabled: Boolean, onDismiss: () -> Unit, onAction: () -> Unit,
    content: @Composable () -> Unit,
) {
    // Nearly as wide as the phone (the platform's default dialog is too narrow for the top row).
    Dialog(onDismiss, DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(shape = RoundedCornerShape(16.dp), color = Theme.card, modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp)) {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    TextButton(onDismiss) { Text("Cancel", color = Theme.accent, fontSize = 15.sp, maxLines = 1, softWrap = false) }
                    Text(
                        title, color = Theme.text, fontSize = 16.sp, fontWeight = FontWeight.Bold, maxLines = 1,
                        overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center, modifier = Modifier.weight(1f),
                    )
                    TextButton(onAction, enabled = actionEnabled) {
                        Text(action, color = if (actionEnabled) Theme.accent else Theme.disabled, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, softWrap = false)
                    }
                }
                content()
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsDialog(onDismiss: () -> Unit) {
    val model = App.model
    var server by remember { mutableStateOf(model.settings.server) }
    var username by remember { mutableStateOf(model.settings.username) }
    var password by remember { mutableStateOf(model.settings.password) }
    var format by remember { mutableStateOf(model.settings.streamFormat) }
    SheetDialog(
        "Settings", "Save & Connect", server.isNotBlank() && username.isNotBlank(), onDismiss,
        onAction = {
            val s = model.settings
            val changed = server != s.server || username != s.username || password != s.password
            model.settings = s.copy(server = server.trim(), username = username.trim(), password = password.trim(), streamFormat = format)
            // A new account replaces everything from the old one.
            if (changed) model.switchAccount() else if (model.catalog == null) model.reload(force = false)
            onDismiss()
        },
    ) {
        T("IPTV ACCOUNT", size = 12.sp, weight = FontWeight.SemiBold, color = Theme.muted)
        OutlinedTextField(
            server, { server = it }, Modifier.fillMaxWidth(), label = { Text("Server, e.g. http://example.com:8080") }, singleLine = true,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Uri), colors = fieldColors(),
        )
        OutlinedTextField(
            username, { username = it }, Modifier.fillMaxWidth(), label = { Text("Username") }, singleLine = true,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false), colors = fieldColors(),
        )
        OutlinedTextField(
            password, { password = it }, Modifier.fillMaxWidth(), label = { Text("Password") }, singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Password), colors = fieldColors(),
        )
        T("LIVE STREAM FORMAT", size = 12.sp, weight = FontWeight.SemiBold, color = Theme.muted, modifier = Modifier.padding(top = 6.dp))
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
            val options = listOf("ts" to "TS", "m3u8" to "M3U8 (HLS)")
            options.forEachIndexed { i, (value, label) ->
                SegmentedButton(
                    format == value, { format = value }, SegmentedButtonDefaults.itemShape(i, options.size),
                    colors = SegmentedButtonDefaults.colors(
                        activeContainerColor = Theme.accentSoft, activeContentColor = Theme.accent, activeBorderColor = Theme.selectedLine,
                        inactiveContainerColor = Theme.card, inactiveContentColor = Theme.text, inactiveBorderColor = Theme.lineStrong,
                    ),
                ) { Text(label) }
            }
        }
        T("If a channel won't play, try the other format.", size = 13.sp, color = Theme.muted)
        if (model.status.isNotEmpty()) {
            T("STATUS", size = 12.sp, weight = FontWeight.SemiBold, color = Theme.muted, modifier = Modifier.padding(top = 6.dp))
            T(model.status, size = 15.sp, color = Theme.muted)
        }
    }
}

/** Add a stream by its URL to Quick Access. */
@Composable
fun AddStreamDialog(onDismiss: () -> Unit) {
    val model = App.model
    var name by remember { mutableStateOf("") }
    var url by remember { mutableStateOf("") }
    SheetDialog(
        "Add to Quick Access", "Add", url.isNotBlank(), onDismiss,
        onAction = {
            val n = name.trim()
            model.setChannels(
                model.settings.channels + Channel(n.ifEmpty { "Channel ${model.settings.channels.size + 1}" }, customURL = url.trim())
            )
            onDismiss()
        },
    ) {
        OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), label = { Text("Name") }, singleLine = true, colors = fieldColors())
        OutlinedTextField(
            url, { url = it }, Modifier.fillMaxWidth(), label = { Text("Stream URL (http://…)") }, singleLine = true,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Uri), colors = fieldColors(),
        )
        T("Channels from your IPTV list are added with the ☆ in the Live tab.", size = 13.sp, color = Theme.muted)
    }
}
