import SwiftUI

/// Server login and stream format. Saving reconnects.
struct SettingsView: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.dismiss) private var dismiss
    @State private var server = ""
    @State private var username = ""
    @State private var password = ""
    @State private var format = "ts"

    var body: some View {
        NavigationStack {
            Form {
                Section("IPTV account") {
                    TextField("Server, e.g. http://example.com:8080", text: $server)
                        .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                    TextField("Username", text: $username)
                        .textInputAutocapitalization(.never).autocorrectionDisabled()
                    SecureField("Password", text: $password)
                }
                Section {
                    Picker("Live stream format", selection: $format) {
                        Text("TS").tag("ts")
                        Text("M3U8 (HLS)").tag("m3u8")
                    }
                    .pickerStyle(.segmented)
                } header: {
                    Text("Live stream format")
                } footer: {
                    Text("If a channel won't play, try the other format.")
                }
                if !model.status.isEmpty {
                    Section("Status") { Text(model.status).foregroundStyle(.secondary) }
                }
            }
            .navigationTitle("Settings")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save & Connect") {
                        let changed = server != model.settings.server || username != model.settings.username || password != model.settings.password
                        model.settings.server = server.trimmingCharacters(in: .whitespaces)
                        model.settings.username = username.trimmingCharacters(in: .whitespaces)
                        model.settings.password = password.trimmingCharacters(in: .whitespaces)
                        model.settings.streamFormat = format
                        // A new account replaces everything from the old one.
                        if changed { model.switchAccount() } else if model.catalog == nil { model.reload(force: false) }
                        dismiss()
                    }
                    .disabled(server.trimmingCharacters(in: .whitespaces).isEmpty || username.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onAppear {
                server = model.settings.server
                username = model.settings.username
                password = model.settings.password
                format = model.settings.streamFormat
            }
        }
    }
}
