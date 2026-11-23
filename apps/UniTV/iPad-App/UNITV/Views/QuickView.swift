import SwiftUI
import UniformTypeIdentifiers

// Quick Access: the player on top and the favourite channels under it as
// numbered tiles. "Edit order" lets tiles be dragged, removed and added.
// Port of the Windows app's ui/quick.rs.

private let tileHeight: CGFloat = 60
private let tileGap: CGFloat = 10

struct QuickView: View {
    @EnvironmentObject var model: AppModel
    @State private var adding = false

    private var shown: [Int] {
        let q = (model.search[.quick] ?? "").trimmingCharacters(in: .whitespaces).lowercased()
        return model.settings.channels.indices.filter { q.isEmpty || model.settings.channels[$0].name.lowercased().contains(q) }
    }

    var body: some View {
        GeometryReader { geo in
            let cols = geo.size.width > 1000 ? 8 : 5
            let rows: CGFloat = 2
            let gridH = rows * (tileHeight + tileGap) - tileGap
            let room = geo.size.height - 20 - 44 - 14
            let gridShown = min(gridH, max(room - 300, tileHeight))
            let cardH = min(room - gridShown, geo.size.width * 9 / 16 + controlsHeight)
            VStack(alignment: .leading, spacing: 0) {
                PlayerCard().frame(height: max(cardH, 200))
                HStack {
                    SectionTitle(title: "Quick Access channels", count: shown.count)
                    Spacer()
                    AppButton(label: model.quickEditing ? "Done" : "Edit order", height: 40) {
                        withAnimation { model.quickEditing.toggle() }
                    }
                }
                .frame(height: 44)
                .padding(.top, 20)
                if model.settings.channels.isEmpty && !model.quickEditing {
                    Text("Add channels with the ☆ in the Live tab, or tap Edit order to add your own.")
                        .font(.system(size: 15)).foregroundStyle(Theme.muted)
                        .frame(maxWidth: .infinity, minHeight: 120)
                } else {
                    ScrollView {
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: tileGap), count: cols), spacing: tileGap) {
                            ForEach(shown, id: \.self) { i in
                                QuickTile(index: i)
                            }
                            if model.quickEditing {
                                AddTile { adding = true }
                            }
                        }
                        .padding(.vertical, 2)
                    }
                    .scrollIndicators(.hidden)
                    .padding(.top, 14)
                }
            }
        }
        .sheet(isPresented: $adding) { AddStreamSheet() }
    }
}

struct QuickTile: View {
    @EnvironmentObject var model: AppModel
    let index: Int
    @State private var dropTarget = false

    var body: some View {
        let ch = model.settings.channels[index]
        let playing = model.quickPlaying == index
        let editing = model.quickEditing
        ZStack(alignment: .topLeading) {
            RoundedRectangle(cornerRadius: 12).fill(playing ? Theme.accentSoft : Theme.card)
            RoundedRectangle(cornerRadius: 12)
                .strokeBorder(dropTarget ? Theme.accent : playing ? Theme.accent : Theme.line, lineWidth: dropTarget ? 2 : 1)
            HStack(spacing: 8) {
                Text("\(index + 1)").font(.system(size: 11)).foregroundStyle(playing ? Theme.accentHover : Theme.muted)
                    .frame(minWidth: 16, alignment: .leading)
                Text(ch.name).font(.system(size: 13, weight: .bold)).foregroundStyle(Theme.text).lineLimit(2)
                    .minimumScaleFactor(0.85)
                Spacer(minLength: 0)
                if playing && !editing {
                    Image(systemName: "chart.bar.fill").font(.system(size: 11)).foregroundStyle(Theme.accent)
                }
            }
            .padding(.horizontal, 10)
            .frame(maxHeight: .infinity)
            .padding(.trailing, editing ? 30 : 0)
            if editing {
                Button {
                    withAnimation { _ = model.settings.channels.remove(at: index) }
                } label: {
                    Image(systemName: "xmark").font(.system(size: 13, weight: .bold)).foregroundStyle(Theme.text)
                        .frame(width: 30, height: 30).background(Circle().fill(Theme.lineStronger))
                        .frame(width: touchSize, height: touchSize)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing)
                .accessibilityLabel("Remove \(ch.name)")
            }
        }
        .frame(height: tileHeight)
        .contentShape(RoundedRectangle(cornerRadius: 12))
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

/// In Edit order: drag a tile onto another to move it there.
private struct Reorderable: ViewModifier {
    @EnvironmentObject var model: AppModel
    let index: Int
    let enabled: Bool
    @Binding var target: Bool

    func body(content: Content) -> some View {
        if enabled {
            content
                .draggable(String(index)) {
                    Text(model.settings.channels[index].name).font(.system(size: 14, weight: .bold)).padding(14)
                        .background(RoundedRectangle(cornerRadius: 12).fill(Theme.raised))
                }
                .dropDestination(for: String.self) { items, _ in
                    guard let from = items.first.flatMap(Int.init), from != index, model.settings.channels.indices.contains(from) else { return false }
                    withAnimation(.spring(duration: 0.3)) {
                        let ch = model.settings.channels.remove(at: from)
                        model.settings.channels.insert(ch, at: index)
                    }
                    return true
                } isTargeted: { target = $0 }
        } else {
            content
        }
    }
}

private struct AddTile: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            VStack(spacing: 6) {
                Image(systemName: "plus").font(.system(size: 18, weight: .semibold))
                Text("Add").font(.system(size: 14, weight: .semibold))
            }
            .foregroundStyle(Theme.muted)
            .frame(maxWidth: .infinity, minHeight: tileHeight)
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Theme.lineStrong, style: StrokeStyle(lineWidth: 1, dash: [5])))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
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
