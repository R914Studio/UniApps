import SwiftUI

// The Picture panel (from the ✦ button by the player): AI upscaling and the
// other picture settings, one set for everything that plays. Changes show
// at once. Port of the Windows app's Picture panel (ui/player.rs), without
// what needs an NVIDIA graphics card.

struct PicturePanel: View {
    @EnvironmentObject var model: AppModel
    @EnvironmentObject var player: MPVPlayer

    var body: some View {
        let p = Binding(get: { model.settings.picture }, set: { model.settings.picture = $0 })
        ScrollView {
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text("Picture").font(.system(size: 19, weight: .bold)).foregroundStyle(Theme.text)
                    Spacer()
                    Button("Reset") { model.settings.picture = Picture() }
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(model.settings.picture == Picture() ? Theme.disabled : Theme.accent)
                        .disabled(model.settings.picture == Picture())
                        .accessibilityHint("Back to the recommended settings")
                }
                Text("Applies to everything you watch.").font(.system(size: 13)).foregroundStyle(Theme.muted)
                    .padding(.bottom, 8)

                SwitchRow(title: "AI upscaling", detail: upscaleDetail, on: p.aiUpscale, enabled: Upscaler.supported)
                SwitchRow(title: "Deinterlace",
                          detail: "Removes the comb lines interlaced channels (often sports) show in motion. Other video is left alone.",
                          on: p.deinterlace)
                SwitchRow(title: "Deband", detail: "Smooths the stripes compressed streams show in skies and dark scenes.", on: p.deband)
                SwitchRow(title: "Sharper scaling", detail: "Higher-quality colour and resizing, using more of the processor.", on: p.hqScaling)

                Rectangle().fill(Theme.line).frame(height: 1).padding(.vertical, 8)
                SliderRow(title: "Sharpness", value: p.sharpness, range: 0...100)
                SliderRow(title: "Brightness", value: p.brightness, range: -50...50)
                SliderRow(title: "Contrast", value: p.contrast, range: -50...50)
                SliderRow(title: "Saturation", value: p.saturation, range: -50...50)
                SliderRow(title: "Gamma", value: p.gamma, range: -50...50)
                Text("Double-tap a slider's number to reset it. Smooth motion and HDR need a PC graphics card, so they're only in the Windows app.")
                    .font(.system(size: 12)).foregroundStyle(Theme.muted).padding(.top, 6)
            }
            .padding(20)
        }
        .frame(maxWidth: .infinity)
        .background(Theme.card)
        .presentationBackground(Theme.card)
        // A sheet from the bottom on the phone, half or full height.
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }

    private var upscaleDetail: String {
        guard Upscaler.supported else { return "Needs an iPhone with a newer Apple chip." }
        let now = player.upscaling ? " On now." : ""
        return "Apple's MetalFX on the iPhone's graphics chip rebuilds detail as it enlarges the picture to your screen. Pauses in picture-in-picture.\(now)"
    }
}

private struct SwitchRow: View {
    let title: String
    let detail: String
    @Binding var on: Bool
    var enabled = true

    var body: some View {
        Toggle(isOn: Binding(get: { on && enabled }, set: { on = $0 })) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.system(size: 15, weight: .semibold)).foregroundStyle(enabled ? Theme.text : Theme.disabled)
                Text(detail).font(.system(size: 12)).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
            }
        }
        .tint(Theme.accent)
        .disabled(!enabled)
        .padding(.vertical, 6)
    }
}

private struct SliderRow: View {
    let title: String
    @Binding var value: Double
    let range: ClosedRange<Double>

    var body: some View {
        HStack(spacing: 12) {
            Text(title).font(.system(size: 14)).foregroundStyle(Theme.text).frame(width: 88, alignment: .leading)
            Slider(value: Binding(get: { value }, set: { value = $0.rounded() }), in: range)
            Text(shown).font(.system(size: 13)).monospacedDigit().foregroundStyle(Theme.muted)
                .frame(width: 38, alignment: .trailing)
                .contentShape(Rectangle())
                .onTapGesture(count: 2) { value = 0 }
                .accessibilityHint("Double-tap to reset")
        }
        .frame(height: 40)
    }

    private var shown: String {
        let v = Int(value.rounded())
        return v == 0 ? "0" : range.lowerBound < 0 && v > 0 ? "+\(v)" : "\(v)"
    }
}

/// The ✦ button that opens the Picture panel.
struct PictureButton: View {
    @EnvironmentObject var model: AppModel
    /// The full-screen controls' button (only one of the two shows the panel).
    var fullscreen = false
    var height: CGFloat = touchSize

    var body: some View {
        let open = Binding(get: { model.pictureOpen && model.fullscreen == fullscreen }, set: { model.pictureOpen = $0 })
        AppButton(kind: .ghost, icon: "wand.and.stars", height: height) { model.pictureOpen.toggle() }
            .accessibilityLabel("Picture: AI upscaling, sharpness, brightness…")
            .sheet(isPresented: open) { PicturePanel() }
    }
}

/// The picture's size ("1080p · 50 fps", ✦ when AI upscaling enlarges it).
struct ResolutionBadge: View {
    @EnvironmentObject var player: MPVPlayer

    var body: some View {
        if let info = player.videoInfo {
            Badge(text: player.upscaling ? "\(info) · ✦ AI" : info, fill: .black.opacity(0.85), color: Theme.muted)
                .fixedSize()
                .accessibilityLabel(player.upscaling ? "\(info), enhanced by AI upscaling" : info)
        }
    }
}
