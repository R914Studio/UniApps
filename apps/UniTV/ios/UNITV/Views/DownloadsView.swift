import SwiftUI

// The Downloads tab: movies and episodes saved on the iPad, with what's
// still downloading. Tap to play, swipe left to delete.

struct DownloadsView: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var downloads: DownloadManager
    @State private var confirmDeleteAll = false

    var body: some View {
        let q = (model.search[.downloads] ?? "").trimmingCharacters(in: .whitespaces).lowercased()
        let items = downloads.items.filter {
            q.isEmpty || $0.title.lowercased().contains(q) || $0.seriesTitle.lowercased().contains(q)
        }
        let movies = items.filter { $0.kind == .movie }.sorted { $0.added > $1.added }
        let episodes = items.filter { $0.kind == .episode }
        let series = Dictionary(grouping: episodes, by: \.seriesID)
            .sorted { ($0.value.first?.seriesTitle ?? "") < ($1.value.first?.seriesTitle ?? "") }
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 14) {
                SectionTitle(title: "Downloads", count: downloads.items.count)
                Text("Using \(formatBytes(downloads.usedBytes)) · \(formatBytes(downloads.freeBytes)) free on this iPad")
                    .font(.system(size: 13)).foregroundStyle(Theme.muted)
                Spacer()
                if !downloads.items.isEmpty {
                    AppButton(icon: "trash", label: "Delete all", height: 40) { confirmDeleteAll = true }
                }
            }
            if items.isEmpty {
                VStack(spacing: 12) {
                    Image(systemName: "arrow.down.circle").font(.system(size: 44)).foregroundStyle(Theme.muted)
                    Text(downloads.items.isEmpty
                         ? "Nothing downloaded yet. Tap the download button on a movie or an episode to watch it offline."
                         : "No downloads match the search.")
                        .font(.system(size: 16)).foregroundStyle(Theme.muted).multilineTextAlignment(.center)
                }
                .frame(maxWidth: 460)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List {
                    if !movies.isEmpty {
                        Section { ForEach(movies) { DownloadRow(item: $0) } } header: { header("Movies") }
                    }
                    ForEach(series, id: \.key) { _, eps in
                        Section {
                            ForEach(eps.sorted { ($0.season, $0.episode) < ($1.season, $1.episode) }) { DownloadRow(item: $0) }
                        } header: {
                            header(eps.first?.seriesTitle ?? "Series")
                        }
                    }
                }
                .listStyle(.plain)
                .scrollContentBackground(.hidden)
                .environment(\.defaultMinListRowHeight, 88)
            }
        }
        .confirmationDialog("Delete all downloads?", isPresented: $confirmDeleteAll, titleVisibility: .visible) {
            Button("Delete all \(downloads.items.count) downloads", role: .destructive) { downloads.deleteAll() }
        } message: {
            Text("This frees \(formatBytes(downloads.usedBytes)) on your iPad.")
        }
    }

    private func header(_ title: String) -> some View {
        Text(title).font(.system(size: 17, weight: .bold)).foregroundStyle(Theme.text)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Theme.bg)
    }
}

struct DownloadRow: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var downloads: DownloadManager
    let item: DownloadItem

    var body: some View {
        let progress = model.library.progress[item.id]
        HStack(spacing: 16) {
            RemoteImage(url: item.image, size: .poster) {
                ZStack {
                    Theme.placeholder(item.seriesTitle.isEmpty ? item.title : item.seriesTitle)
                    if item.kind == .episode {
                        Text("E\(item.episode)").font(.system(size: 16, weight: .bold)).foregroundStyle(.white)
                    }
                }
            }
            .frame(width: 112, height: 64)
            .clipShape(RoundedRectangle(cornerRadius: 8))
            VStack(alignment: .leading, spacing: 5) {
                Text(item.kind == .episode ? "S\(item.season) · E\(item.episode) · \(item.title)" : item.title)
                    .font(.system(size: 16, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                switch item.state {
                case .done:
                    HStack(spacing: 10) {
                        Text([formatBytes(item.total), item.durationSecs > 0 ? formatMinutes(Double(item.durationSecs)) : ""]
                            .filter { !$0.isEmpty }.joined(separator: " · "))
                            .font(.system(size: 13)).foregroundStyle(Theme.muted)
                        if let p = progress, p.pos > 0 {
                            ProgressLine(fraction: p.finished ? 1 : p.fraction).frame(maxWidth: 160)
                        }
                    }
                case .downloading, .queued, .paused:
                    ProgressLine(fraction: item.fraction, height: 4).frame(maxWidth: 360)
                    Text(item.state == .queued ? "Waiting…"
                         : "\(item.state == .paused ? "Paused · " : "")\(Int(item.fraction * 100))% · \(formatBytes(item.received)) of \(formatBytes(item.total))")
                        .font(.system(size: 13)).foregroundStyle(item.state == .paused ? Theme.muted : Theme.accent)
                    if item.state == .paused && !item.error.isEmpty {
                        Text(item.error).font(.system(size: 12)).foregroundStyle(Theme.muted).lineLimit(2)
                    }
                case .failed:
                    Text(item.error.isEmpty ? "Download failed." : item.error)
                        .font(.system(size: 13)).foregroundStyle(Theme.live).lineLimit(2)
                }
            }
            Spacer(minLength: 8)
            switch item.state {
            case .done:
                Button { model.playDownload(item) } label: {
                    Image(systemName: "play.fill").font(.system(size: 17, weight: .bold)).foregroundStyle(Theme.bg)
                        .frame(width: 48, height: 48).background(Circle().fill(Theme.accent))
                }
                .buttonStyle(PressStyle())
                .accessibilityLabel("Play")
                AppButton(kind: .soft, icon: "trash") { downloads.delete(item.id) }.accessibilityLabel("Delete download")
            case .downloading, .queued:
                AppButton(kind: .soft, icon: "pause.fill", label: "Pause") { downloads.pause(item.id) }
                AppButton(kind: .soft, icon: "xmark") { downloads.cancel(item.id) }.accessibilityLabel("Cancel download")
            case .paused:
                AppButton(kind: .soft, icon: "play.fill", label: "Resume") { downloads.resume(item.id) }
                AppButton(kind: .soft, icon: "xmark") { downloads.cancel(item.id) }.accessibilityLabel("Cancel download")
            case .failed:
                AppButton(kind: .soft, icon: "arrow.clockwise", label: "Retry") { downloads.retry(item.id) }
                AppButton(kind: .soft, icon: "trash") { downloads.delete(item.id) }.accessibilityLabel("Delete download")
            }
        }
        .padding(.vertical, 10)
        .listRowBackground(Theme.card)
        .listRowSeparatorTint(Theme.line)
        .contentShape(Rectangle())
        .onTapGesture { if item.state == .done { model.playDownload(item) } }
        .swipeActions(edge: .trailing) {
            Button(role: .destructive) { downloads.delete(item.id) } label: { Label("Delete", systemImage: "trash") }
        }
        .contextMenu {
            if item.state == .done {
                Button { model.playDownload(item) } label: { Label("Play", systemImage: "play.fill") }
                Button { model.playDownload(item, fromStart: true) } label: { Label("Play from the start", systemImage: "backward.end") }
            }
            if item.state == .downloading || item.state == .queued {
                Button { downloads.pause(item.id) } label: { Label("Pause", systemImage: "pause.fill") }
            }
            if item.state == .paused {
                Button { downloads.resume(item.id) } label: { Label("Resume", systemImage: "play.fill") }
            }
            Button(role: .destructive) { downloads.delete(item.id) } label: {
                Label(item.state == .done ? "Delete download" : "Cancel download", systemImage: "trash")
            }
        }
    }
}

/// Download a movie or episode: an arrow, a progress ring while it
/// downloads (tap to pause, tap again to resume; long-press to cancel),
/// a check when it's on the iPad.
struct DownloadButton: View {
    @EnvironmentObject var downloads: DownloadManager
    @State private var confirmDelete = false
    let id: String
    /// Show the state as text next to the icon (movie hero).
    var wide = false
    var height: CGFloat = touchSize
    let start: () -> Void

    var body: some View {
        let item = downloads.item(id)
        Button {
            switch item?.state {
            case nil: start()
            case .queued?, .downloading?: downloads.pause(id)
            case .paused?: downloads.resume(id)
            case .failed?: downloads.retry(id)
            case .done?: confirmDelete = true
            }
        } label: {
            HStack(spacing: 8) {
                icon(item)
                if wide { Text(label(item)).font(.system(size: 15, weight: .semibold)).lineLimit(1).fixedSize() }
            }
            .foregroundStyle(item?.state == .done ? Theme.accent : item?.state == .failed ? Theme.live : Theme.text)
            .padding(.horizontal, wide ? 16 : 0)
            .frame(minWidth: height, minHeight: height)
            .background(RoundedRectangle(cornerRadius: 10).fill(wide ? Theme.raised : Color.clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .accessibilityLabel(label(item))
        .confirmationDialog("Delete this download?", isPresented: $confirmDelete, titleVisibility: .visible) {
            Button("Delete download", role: .destructive) { downloads.delete(id) }
        } message: {
            Text("It will be removed from this iPad. You can download it again later.")
        }
        .contextMenu {
            if let item, item.state != .done {
                if item.state == .paused { Button { downloads.resume(id) } label: { Label("Resume", systemImage: "play.fill") } }
                if item.state == .downloading || item.state == .queued {
                    Button { downloads.pause(id) } label: { Label("Pause", systemImage: "pause.fill") }
                }
                Button(role: .destructive) { downloads.cancel(id) } label: { Label("Cancel download", systemImage: "xmark") }
            } else if item?.state == .done {
                Button(role: .destructive) { downloads.delete(id) } label: { Label("Delete download", systemImage: "trash") }
            }
        }
        .sensoryFeedback(.success, trigger: item?.state == .done)
    }

    @ViewBuilder private func icon(_ item: DownloadItem?) -> some View {
        switch item?.state {
        case nil:
            Image(systemName: "arrow.down.circle").font(.system(size: 19, weight: .semibold))
        case .queued?, .downloading?, .paused?:
            let paused = item?.state == .paused
            ZStack {
                Circle().stroke(Theme.lineStronger, lineWidth: 3)
                Circle().trim(from: 0, to: max(item?.fraction ?? 0, 0.02))
                    .stroke(paused ? Theme.muted : Theme.accent, style: StrokeStyle(lineWidth: 3, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                    .animation(.linear(duration: 0.3), value: item?.fraction)
                Image(systemName: paused ? "play.fill" : "pause.fill").font(.system(size: 8, weight: .bold))
                    .foregroundStyle(paused ? Theme.text : Theme.accent)
            }
            .frame(width: 22, height: 22)
        case .done?:
            Image(systemName: "checkmark.circle.fill").font(.system(size: 19, weight: .semibold))
        case .failed?:
            Image(systemName: "exclamationmark.arrow.circlepath").font(.system(size: 18, weight: .semibold))
        }
    }

    private func label(_ item: DownloadItem?) -> String {
        switch item?.state {
        case nil: return "Download"
        case .queued?: return "Waiting…"
        case .downloading?: return "Downloading \(Int((item?.fraction ?? 0) * 100))%"
        case .paused?: return "Paused \(Int((item?.fraction ?? 0) * 100))% · Resume"
        case .done?: return "Downloaded · Delete"
        case .failed?: return "Retry download"
        }
    }
}
