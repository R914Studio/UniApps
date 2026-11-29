import SwiftUI
import UniformTypeIdentifiers

// Quick Access, laid out like the Windows app's: the favourite channels as a
// list on the left (logo and name), the player on the right, and what's on
// now under it. "Edit order" lets rows be dragged, removed and added.
// Port of the Windows app's ui/quick.rs.

private let listWidth: CGFloat = 320
private let minList: CGFloat = 240
private let rowHeight: CGFloat = 56
private let logoSize: CGFloat = 38
private let headerHeight: CGFloat = 56
/// Room under the player for what's on now.
private let infoHeight: CGFloat = 96
private let gap: CGFloat = 16

struct QuickView: View {
    @EnvironmentObject var model: AppModel
    @State private var adding = false

    var body: some View {
        GeometryReader { geo in
            let listW = max(min(listWidth, geo.size.width * 0.34), minList)
            let rightW = geo.size.width - listW - gap
            // The player as big as fits with what's on now under it.
            let cardH = min(rightW * 9 / 16 + controlsHeight, geo.size.height - infoHeight - gap)
            HStack(alignment: .top, spacing: gap) {
                QuickList(adding: $adding).frame(width: listW)
                VStack(alignment: .leading, spacing: gap) {
                    PlayerCard(idle: "Pick a channel on the left").frame(height: max(cardH, 200))
                    QuickNowOn()
                    Spacer(minLength: 0)
                }
                .frame(width: rightW)
            }
            .padding(.bottom, 16)
        }
        .sheet(isPresented: $adding) { AddStreamSheet() }
    }
}

/// The Quick Access channels: title, count and Edit order, then the rows.
private struct QuickList: View {
    @EnvironmentObject var model: AppModel
    @Binding var adding: Bool

    private var shown: [Int] {
        let q = (model.search[.quick] ?? "").trimmingCharacters(in: .whitespaces).lowercased()
        return model.settings.channels.indices.filter { q.isEmpty || model.settings.channels[$0].name.lowercased().contains(q) }
    }

    var body: some View {
        let rows = shown
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                SectionTitle(title: "Quick Access", count: rows.count)
                Spacer(minLength: 4)
                AppButton(label: model.quickEditing ? "Done" : "Edit order", height: 38) {
                    withAnimation { model.quickEditing.toggle() }
                }
            }
            .padding(.horizontal, 16)
            .frame(height: headerHeight)
            Rectangle().fill(Theme.line).frame(height: 1)
            if model.settings.channels.isEmpty && !model.quickEditing {
                Text("Add channels with the ☆ in the Live tab, or tap Edit order to add your own.")
                    .font(.system(size: 15)).foregroundStyle(Theme.muted).multilineTextAlignment(.center)
                    .padding(24)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(spacing: 0) {
                            ForEach(rows, id: \.self) { i in
                                QuickRow(index: i).id(model.settings.channels[i].id)
                            }
                            if model.quickEditing { AddRow { adding = true } }
                        }
                        .padding(.vertical, 4)
                    }
                    .scrollIndicators(.hidden)
                    .onChange(of: model.quickPlaying) { _, i in
                        if let i, model.settings.channels.indices.contains(i) {
                            withAnimation { proxy.scrollTo(model.settings.channels[i].id) }
                        }
                    }
                }
            }
        }
        .frame(maxHeight: .infinity, alignment: .top)
        .background(RoundedRectangle(cornerRadius: 14).fill(Theme.card))
        .clipShape(RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(Theme.line))
    }
}

/// A channel's logo, or its initials on a tinted tile for streams of your own.
private struct QuickLogo: View {
    @EnvironmentObject var model: AppModel
    let channel: Channel
    var size: CGFloat

    var body: some View {
        if channel.customURL.isEmpty, let s = model.catalog?.live(channel.streamID) {
            ChannelLogo(stream: s, size: size)
        } else {
            RoundedRectangle(cornerRadius: size * 0.2)
                .fill(Theme.placeholder(channel.name))
                .overlay {
                    Text(initials(channel.name)).font(.system(size: size * 0.32, weight: .bold)).foregroundStyle(Theme.text)
                }
                .frame(width: size, height: size)
        }
    }
}

private struct QuickRow: View {
    @EnvironmentObject var model: AppModel
    let index: Int
    @State private var dropTarget = false

    var body: some View {
        let ch = model.settings.channels[index]
        let playing = model.quickPlaying == index
        let editing = model.quickEditing
        HStack(spacing: 12) {
            // The grip: drag it to move the channel (any time, as in the Live
            // tab's categories).
            Image(systemName: "line.3.horizontal").font(.system(size: 14, weight: .semibold)).foregroundStyle(Theme.disabled)
                .frame(width: 30, height: rowHeight)
                .contentShape(Rectangle())
                .draggable(String(index)) {
                    Text(ch.name).font(.system(size: 15, weight: .semibold)).padding(.horizontal, 16).padding(.vertical, 12)
                        .background(RoundedRectangle(cornerRadius: 9).fill(Theme.raised))
                        .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(Theme.accent, lineWidth: 1.5))
                }
                .accessibilityLabel("Drag to move \(ch.name)")
            QuickLogo(channel: ch, size: logoSize)
            Text(ch.name).font(.system(size: 15, weight: .semibold)).foregroundStyle(Theme.text)
                .lineLimit(1).truncationMode(.tail)
            Spacer(minLength: 4)
            if editing {
                Button {
                    withAnimation { _ = model.settings.channels.remove(at: index) }
                } label: {
                    Image(systemName: "xmark").font(.system(size: 12, weight: .bold)).foregroundStyle(Theme.text)
                        .frame(width: 28, height: 28).background(Circle().fill(Theme.lineStronger))
                        .frame(width: touchSize, height: touchSize)
                }
                .buttonStyle(PressStyle())
                .accessibilityLabel("Remove \(ch.name)")
            } else if playing {
                Image(systemName: "chart.bar.fill").font(.system(size: 12)).foregroundStyle(Theme.accent)
                    .symbolEffect(.variableColor.iterative, isActive: model.isPlaying)
            }
        }
        .padding(.leading, 4)
        .padding(.trailing, 8)
        .frame(height: rowHeight)
        .background(playing ? Theme.accentSoft : Color.clear)
        .overlay(alignment: .leading) { if playing { Rectangle().fill(Theme.accent).frame(width: 3) } }
        .overlay(alignment: .top) { if dropTarget { Capsule().fill(Theme.accent).frame(height: 3) } }
        .contentShape(Rectangle())
        .onTapGesture { if !editing { model.playChannel(index) } }
        .contextMenu {
            Button { model.playChannel(index) } label: { Label("Play", systemImage: "play.fill") }
            Button(role: .destructive) { model.settings.channels.remove(at: index) } label: {
                Label("Remove from Quick Access", systemImage: "trash")
            }
        }
        .modifier(Reorderable(index: index, enabled: editing, target: $dropTarget))
    }
}

/// Drop a dragged channel (by its grip, or the whole row in Edit order) on
/// a row to move it there.
private struct Reorderable: ViewModifier {
    @EnvironmentObject var model: AppModel
    let index: Int
    let enabled: Bool
    @Binding var target: Bool

    func body(content: Content) -> some View {
        Group {
            if enabled {
                content.draggable(String(index)) {
                    Text(model.settings.channels[index].name).font(.system(size: 14, weight: .bold)).padding(14)
                        .background(RoundedRectangle(cornerRadius: 12).fill(Theme.raised))
                }
            } else {
                content
            }
        }
        .dropDestination(for: String.self) { items, _ in
                    guard let from = items.first.flatMap(Int.init), from != index, model.settings.channels.indices.contains(from) else { return false }
                    withAnimation(.spring(duration: 0.3)) {
                        let ch = model.settings.channels.remove(at: from)
                        model.settings.channels.insert(ch, at: index)
                    }
            return true
        } isTargeted: { target = $0 }
    }
}

private struct AddRow: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                Image(systemName: "plus").font(.system(size: 15, weight: .semibold))
                Text("Add a stream").font(.system(size: 15, weight: .semibold))
            }
            .foregroundStyle(Theme.muted)
            .frame(maxWidth: .infinity, minHeight: rowHeight - 10)
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(Theme.lineStrong, style: StrokeStyle(lineWidth: 1, dash: [5])))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}

/// Under the player: the channel playing, what's on now (and how far in),
/// and what's next.
private struct QuickNowOn: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        if let i = model.quickPlaying, model.settings.channels.indices.contains(i) {
            let ch = model.settings.channels[i]
            let stream = ch.customURL.isEmpty ? model.catalog?.live(ch.streamID) : nil
            HStack(alignment: .top, spacing: 16) {
                QuickLogo(channel: ch, size: 56)
                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 10) {
                        Text(ch.name).font(.system(size: 18, weight: .bold)).foregroundStyle(Theme.text).lineLimit(1)
                        ResolutionBadge()
                    }
                    TimelineView(.periodic(from: .now, by: 30)) { _ in
                        programme(stream)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(.top, 2)
        }
    }

    @ViewBuilder private func programme(_ stream: LiveStream?) -> some View {
        let now = nowSecs()
        let progs = stream.map { model.guide?.programmes($0.epgID) ?? [] } ?? []
        if let k = progs.firstIndex(where: { $0.start <= now && now < $0.stop }) {
            let cur = progs[k]
            HStack(spacing: 12) {
                Text("\(clock(cur.start)) – \(clock(cur.stop))").font(.system(size: 13)).foregroundStyle(Theme.muted)
                Text(cur.title).font(.system(size: 14, weight: .semibold)).foregroundStyle(Theme.text).lineLimit(1)
            }
            ProgressLine(fraction: cur.progress(now)).frame(maxWidth: 420)
            if k + 1 < progs.count {
                let next = progs[k + 1]
                Text("Next  \(clock(next.start))  \(next.title)").font(.system(size: 12)).foregroundStyle(Theme.muted).lineLimit(1)
            }
        } else {
            Text(stream == nil ? "Your own stream" : "No programme info").font(.system(size: 13)).foregroundStyle(Theme.muted)
        }
    }
}

/// Add a stream by its URL to Quick Access.
struct AddStreamSheet: View {
    @EnvironmentObject var model: AppModel
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var url = ""

    var body: some View {
        NavigationStack {
            Form {
                TextField("Name", text: $name)
                TextField("Stream URL (http://…)", text: $url)
                    .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                Text("Channels from your IPTV list are added with the ☆ in the Live tab.")
                    .font(.footnote).foregroundStyle(.secondary)
            }
            .navigationTitle("Add to Quick Access")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Add") {
                        let n = name.trimmingCharacters(in: .whitespaces)
                        model.settings.channels.append(Channel(name: n.isEmpty ? "Channel \(model.settings.channels.count + 1)" : n,
                                                               customURL: url.trimmingCharacters(in: .whitespaces)))
                        dismiss()
                    }
                    .disabled(url.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
    }
}
