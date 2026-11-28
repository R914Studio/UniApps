import SwiftUI
import UIKit

/// Two equal columns: the right size for photos and videos on a phone in portrait.
let phoneColumns = [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)]

/// The results section: platform badge, title, author, bulk buttons, tabs and the media grid.
struct ResultsView: View {
    @EnvironmentObject private var model: AppModel
    let result: AnalyzeResult

    private var platform: PlatformInfo { Platforms.info(for: result.platform) }

    private var visibleItems: [MediaItem] {
        result.items.filter { model.filter == .all || $0.kind == model.filter.rawValue }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            VStack(alignment: .leading, spacing: 12) {
                meta
                bulkButtons
            }

            if result.hasBothKinds {
                tabs
            }

            LazyVGrid(columns: phoneColumns, spacing: 10) {
                ForEach(visibleItems) { item in
                    MediaCard(result: result, item: item)
                        .transition(.opacity)
                }
            }
            .animation(.easeOut(duration: 0.2), value: model.filter)
        }
    }

    private var meta: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                Circle().fill(platform.color).frame(width: 8, height: 8)
                Text(platform.name.uppercased())
                    .font(Theme.inter(12.5, .semibold))
                    .tracking(0.75)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(Capsule().fill(Theme.panel2))
            .overlay(Capsule().stroke(Theme.border, lineWidth: 1))

            Text(result.title)
                .font(Theme.inter(16, .semibold))
                .lineSpacing(5)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 6)
                .padding(.bottom, 2)
                .textSelection(.enabled)

            if let author = result.author, !author.isEmpty {
                Text("by \(author)")
                    .font(Theme.inter(14))
                    .foregroundStyle(Theme.muted)
            }
        }
    }

    /// Bulk buttons (the web app's iOS labels: items are saved straight to Photos, no ZIP).
    @ViewBuilder
    private var bulkButtons: some View {
        if result.items.count > 1 {
            VStack(spacing: 8) {
                if result.hasBothKinds && (result.videos.count > 1 || result.images.count > 1) {
                    HStack(spacing: 8) {
                        if result.videos.count > 1 { bulk(.video, "Videos (\(result.videos.count))") }
                        if result.images.count > 1 { bulk(.image, "Images (\(result.images.count))") }
                    }
                }
                bulk(.all, result.hasBothKinds ? "Save everything (\(result.items.count))" : "Save all \(result.items.count)")
            }
        }
    }

    private func bulk(_ filter: MediaFilter, _ label: String) -> some View {
        DownloadButton(state: model.state(AppModel.bulkKey(filter)), idleLabel: label, style: .outline) {
            model.downloadAll(filter)
        }
        .frame(maxWidth: .infinity)
    }

    private var tabs: some View {
        HStack(spacing: 4) {
            tab(.all, "All (\(result.items.count))")
            tab(.video, "Videos (\(result.videos.count))")
            tab(.image, "Images (\(result.images.count))")
        }
        .padding(4)
        .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Theme.panel))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(Theme.border, lineWidth: 1))
        .accessibilityElement(children: .contain)
    }

    private func tab(_ filter: MediaFilter, _ label: String) -> some View {
        let selected = model.filter == filter
        return Button {
            model.filter = filter
            UISelectionFeedbackGenerator().selectionChanged()
        } label: {
            Text(label)
                .font(Theme.inter(14, .medium))
                .foregroundStyle(selected ? Theme.accentBright : Theme.muted)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .padding(.horizontal, 6)
                .frame(maxWidth: .infinity, minHeight: 40)
                .background(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(selected ? Theme.panel2 : .clear)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .stroke(selected ? Theme.accent : .clear, lineWidth: 1.5)
                )
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// One media card: square thumbnail with kind / duration badges, size, quality and download button.
struct MediaCard: View {
    @EnvironmentObject private var model: AppModel
    let result: AnalyzeResult
    let item: MediaItem

    var body: some View {
        VStack(spacing: 0) {
            Color.clear
                .aspectRatio(1, contentMode: .fit)
                .overlay(ThumbnailView(item: item))
                .overlay(alignment: .topLeading) {
                    Text(item.isVideo ? "▶ VIDEO" : "IMAGE")
                        .font(Theme.inter(10.5, .semibold))
                        .tracking(0.7)
                        .foregroundStyle(item.isVideo ? Theme.accentBright : Theme.text)
                        .modifier(PillBadge())
                        .padding(8)
                }
                .overlay(alignment: .bottomTrailing) {
                    if item.duration != nil {
                        Text(Format.duration(item.duration))
                            .font(Theme.inter(10.5, .semibold))
                            .modifier(PillBadge())
                            .padding(8)
                    }
                }
                .clipped()
                .contentShape(Rectangle())

            VStack(spacing: 8) {
                HStack(spacing: 6) {
                    Text(item.dimsLabel(probed: model.probedSizes[item.index]))
                        .font(Theme.inter(12.5))
                        .foregroundStyle(Theme.muted)
                        .lineLimit(1)
                        .minimumScaleFactor(0.75)
                    Spacer(minLength: 0)
                    if item.qualities.count > 1 {
                        QualityMenu(item: item)
                    }
                }
                .frame(height: 34)
                .task(id: "\(model.result?.token ?? "")-\(item.index)") { await model.probeSize(item) }

                DownloadButton(state: model.state(AppModel.cardKey(item.index)),
                               idleLabel: "Save",
                               style: .card) {
                    model.downloadItem(item)
                }
            }
            .padding(8)
        }
        .background(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).fill(Theme.panel))
        .clipShape(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).stroke(Theme.border, lineWidth: 1))
        .accessibilityElement(children: .contain)
        .accessibilityLabel("\(item.isVideo ? "Video" : "Image") \(item.index + 1)")
    }
}

/// The <select class="quality"> equivalent.
struct QualityMenu: View {
    @EnvironmentObject private var model: AppModel
    let item: MediaItem

    var body: some View {
        let selected = model.quality(for: item)
        Menu {
            Picker("Quality", selection: Binding(
                get: { selected },
                set: { model.qualityChanged(for: item, to: $0) })) {
                ForEach(item.qualities) { q in Text(q.label).tag(q.id) }
            }
        } label: {
            HStack(spacing: 6) {
                Text(item.qualities.first { $0.id == selected }?.label ?? "")
                    .lineLimit(1)
                Image(systemName: "chevron.up.chevron.down").font(.system(size: 10, weight: .semibold))
            }
            .font(Theme.inter(12.5))
            .foregroundStyle(Theme.text)
            .padding(.horizontal, 8)
            .frame(minHeight: 34)
            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(Theme.panel2))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(Theme.border, lineWidth: 1))
            .contentShape(Rectangle())
        }
        .accessibilityLabel("Quality")
    }
}

struct PillBadge: ViewModifier {
    func body(content: Content) -> some View {
        content
            .padding(.horizontal, 9)
            .padding(.vertical, 4)
            .background(Capsule().fill(Theme.panel.opacity(0.85)))
            .background(Capsule().fill(.ultraThinMaterial.opacity(0.4)))
    }
}

/// Thumbnail with the "▶" / "🖼" fallback when there's no preview.
struct ThumbnailView: View {
    let item: MediaItem
    @State private var image: UIImage?
    @State private var failed = false

    var body: some View {
        ZStack {
            Theme.thumbBG
            if let image {
                Image(uiImage: image)
                    .resizable()
                    .scaledToFill()
                    .transition(.opacity)
            } else if let url = item.preview?.url, url.hasPrefix("demo:") {
                DemoArtwork(seed: Int(url.dropFirst(5)) ?? 0)
            } else if item.preview == nil || failed {
                Text(item.isVideo ? "▶" : "🖼")
                    .font(.system(size: 42))
                    .opacity(0.35)
            }
        }
        .task(id: item.preview?.url) {
            guard let preview = item.preview, !preview.url.hasPrefix("demo:") else { return }
            if let loaded = await ThumbnailLoader.shared.image(for: preview) {
                withAnimation(.easeOut(duration: 0.2)) { image = loaded }
            } else {
                failed = true
            }
        }
        .accessibilityHidden(true)
        // A filled picture spills past its square (clipped only visually); without
        // this, a tall one covers the Save button of the card above it.
        .allowsHitTesting(false)
    }
}

/// Placeholder artwork for demo mode screenshots.
struct DemoArtwork: View {
    let seed: Int
    private static let palettes: [[UInt32]] = [
        [0xFF7E5F, 0xFEB47B, 0x6A3093], [0x2193B0, 0x6DD5ED, 0x0B486B], [0x8E2DE2, 0x4A00E0, 0xFF4FD8],
        [0x11998E, 0x38EF7D, 0x0F3443], [0xF7971E, 0xFFD200, 0xC2185B], [0x355C7D, 0x6C5B7B, 0xC06C84],
        [0x0F2027, 0x2C5364, 0x7C5CFF],
    ]

    var body: some View {
        let p = Self.palettes[seed % Self.palettes.count]
        ZStack {
            LinearGradient(colors: p.map { Color(hex: $0) }, startPoint: .topLeading, endPoint: .bottomTrailing)
            Circle().fill(Color.white.opacity(0.25)).frame(width: 70).offset(x: 40, y: -50).blur(radius: 2)
            Path { path in
                path.move(to: CGPoint(x: 0, y: 260)); path.addLine(to: CGPoint(x: 90, y: 150))
                path.addLine(to: CGPoint(x: 150, y: 210)); path.addLine(to: CGPoint(x: 230, y: 120))
                path.addLine(to: CGPoint(x: 400, y: 260)); path.closeSubpath()
            }
            .fill(Color.black.opacity(0.3))
        }
    }
}
