import SwiftUI

// UNITV iPad test: logs in to an Xtream Codes IPTV server and downloads the
// live channel list. Paste this whole file over ContentView.swift in a new
// Swift Playgrounds "App" project (see README.md next to this file).

struct LiveChannel: Identifiable {
    let id: String
    let name: String
    let category: String
}

/// An error with a message meant for the screen.
struct TestError: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

@MainActor
final class TestModel: ObservableObject {
    /// What happened, step by step (shown on screen, can be copied).
    @Published var log: [String] = []
    @Published var channels: [LiveChannel] = []
    @Published var busy = false

    func run(server: String, username: String, password: String) async {
        busy = true
        log = []
        channels = []
        defer { busy = false }
        let base = normalize(server)
        note("Server: \(base)")
        let started = Date()
        do {
            // 1. Log in: the account info.
            let info = try await api(base, username, password, action: nil)
            guard let account = (info as? [String: Any])?["user_info"] as? [String: Any] else {
                throw TestError("The server did not return account info. Is it an Xtream Codes server?")
            }
            guard text(account["auth"]) == "1" else {
                throw TestError("Login failed: check the username and password.")
            }
            note("✅ Logged in · account \(text(account["status"])) · max connections \(text(account["max_connections"]))")
            if let expires = Double(text(account["exp_date"])) {
                let date = Date(timeIntervalSince1970: expires).formatted(date: .abbreviated, time: .omitted)
                note("Subscription ends \(date)")
            }

            // 2. Categories, to show each channel's group.
            let categories = try await api(base, username, password, action: "get_live_categories") as? [[String: Any]] ?? []
            var names: [String: String] = [:]
            for c in categories {
                names[text(c["category_id"])] = text(c["category_name"])
            }
            note("✅ \(categories.count) categories")

            // 3. The live channels.
            let streams = try await api(base, username, password, action: "get_live_streams") as? [[String: Any]] ?? []
            channels = streams.compactMap { s in
                let id = text(s["stream_id"])
                guard !id.isEmpty else { return nil }
                return LiveChannel(id: id, name: text(s["name"]), category: names[text(s["category_id"])] ?? "")
            }
            let seconds = String(format: "%.1f", Date().timeIntervalSince(started))
            note("✅ \(channels.count) live channels, in \(seconds) seconds")
        } catch {
            note("❌ \(describe(error))")
        }
    }

    private func note(_ line: String) {
        log.append(line)
    }

    /// Calls player_api.php and returns the decoded JSON.
    private func api(_ base: String, _ user: String, _ pass: String, action: String?) async throws -> Any {
        guard var url = URLComponents(string: base + "/player_api.php") else {
            throw TestError("That server address doesn't look right.")
        }
        url.queryItems = [
            URLQueryItem(name: "username", value: user.trimmingCharacters(in: .whitespaces)),
            URLQueryItem(name: "password", value: pass.trimmingCharacters(in: .whitespaces)),
        ]
        if let action {
            url.queryItems?.append(URLQueryItem(name: "action", value: action))
        }
        var request = URLRequest(url: url.url!)
        request.timeoutInterval = 60
        request.setValue("UNITV/0.1", forHTTPHeaderField: "User-Agent")
        let (data, response) = try await URLSession.shared.data(for: request)
        if let http = response as? HTTPURLResponse, http.statusCode != 200 {
            throw TestError("The server answered with HTTP \(http.statusCode) for \(action ?? "login").")
        }
        do {
            return try JSONSerialization.jsonObject(with: data)
        } catch {
            throw TestError("The server's answer for \(action ?? "login") isn't JSON (\(data.count) bytes).")
        }
    }

    /// The error in words, with the code to tell Claude.
    private func describe(_ error: Error) -> String {
        if let e = error as? TestError {
            return e.message
        }
        let ns = error as NSError
        if ns.domain == NSURLErrorDomain && ns.code == NSURLErrorAppTransportSecurityRequiresSecureConnection {
            return "iPadOS blocked the plain http connection (App Transport Security). Tell Claude: error -1022."
        }
        return "\(ns.localizedDescription) (\(ns.domain) \(ns.code))"
    }
}

/// "example.com:8080/" or a pasted get.php link -> "http://example.com:8080".
func normalize(_ input: String) -> String {
    var s = input.trimmingCharacters(in: .whitespacesAndNewlines)
    for marker in ["/player_api.php", "/get.php", "/live/"] {
        if let r = s.range(of: marker) {
            s = String(s[..<r.lowerBound])
        }
    }
    while s.hasSuffix("/") {
        s.removeLast()
    }
    return s.hasPrefix("http://") || s.hasPrefix("https://") ? s : "http://" + s
}

/// A JSON value (text or number) as text.
func text(_ value: Any?) -> String {
    switch value {
    case let s as String: return s.trimmingCharacters(in: .whitespaces)
    case let n as NSNumber: return n.stringValue
    default: return ""
    }
}

struct ContentView: View {
    // Not remembered between runs: saving settings inside Swift Playgrounds
    // failed with "no permission to save CurrentUser.txt in Documents".
    @State private var server = ""
    @State private var username = ""
    @State private var password = ""
    @StateObject private var model = TestModel()
    @State private var search = ""

    private var shown: [LiveChannel] {
        search.isEmpty ? model.channels : model.channels.filter { $0.name.localizedCaseInsensitiveContains(search) }
    }

    var body: some View {
        NavigationStack {
            Form {
                Section("IPTV login") {
                    TextField("Server, e.g. http://example.com:8080", text: $server)
                        .keyboardType(.URL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    TextField("Username", text: $username)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    SecureField("Password", text: $password)
                    Button {
                        Task { await model.run(server: server, username: username, password: password) }
                    } label: {
                        HStack {
                            Text("Log in and load channels")
                            if model.busy {
                                Spacer()
                                ProgressView()
                            }
                        }
                    }
                    .disabled(model.busy || server.isEmpty || username.isEmpty)
                }
                if !model.log.isEmpty {
                    Section("What happened") {
                        ForEach(Array(model.log.enumerated()), id: \.offset) { _, line in
                            Text(line).textSelection(.enabled)
                        }
                    }
                }
                if !model.channels.isEmpty {
                    Section("Live channels (\(shown.count))") {
                        ForEach(shown) { channel in
                            VStack(alignment: .leading, spacing: 2) {
                                Text(channel.name)
                                if !channel.category.isEmpty {
                                    Text(channel.category).font(.caption).foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                }
            }
            .navigationTitle("UNITV iPad test")
            .searchable(text: $search, prompt: "Search channels")
        }
    }
}
