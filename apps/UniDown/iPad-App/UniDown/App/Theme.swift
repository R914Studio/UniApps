import SwiftUI
import UIKit

/// Colours and fonts, the same values as Web-App/static/styles.css. They follow the
/// UniApps design language (UniView is the reference): dark green carries the
/// structure, golden yellow marks whatever is active or interactive.
enum Theme {
    /// bg.canvas: the page background, thumbnails.
    static let bg = Color(hex: 0x0A1F19)
    /// bg.surface: the search bar, cards, panels.
    static let panel = Color(hex: 0x0F3D2E)
    /// bg.raised: buttons, the selected tab.
    static let panel2 = Color(hex: 0x145A42)
    /// bg.hover
    static let hover = Color(hex: 0x1C6E51)
    /// Panel and card borders: gold.deep at 60%.
    static let border = Color(hex: 0x9C7A1E).opacity(0.6)
    static let text = Color(hex: 0xF3EBD3)
    static let muted = Color(hex: 0x8FAE9E)
    static let faint = Color(hex: 0x8FAE9E)
    /// gold: focus ring, current item, outlines of primary buttons.
    static let accent = Color(hex: 0xD4A72C)
    /// gold.bright: labels of primary buttons, highlights, progress.
    static let accentBright = Color(hex: 0xF2C94C)
    /// gold.deep: pressed state.
    static let accentDeep = Color(hex: 0x9C7A1E)
    static let thumbBG = Color(hex: 0x0A1F19)
    static let radius: CGFloat = 10

    /// Gold logo gradient (top to bottom), as in the UniApps logos.
    static let logoGradient = LinearGradient(colors: [Color(hex: 0xF6D365), Color(hex: 0xC9961E)],
                                             startPoint: .top, endPoint: .bottom)

    // Fonts: Inter for UI text, Space Grotesk Bold for the logo (bundled, OFL).
    static func inter(_ size: CGFloat, _ weight: Font.Weight = .regular) -> Font {
        let name: String
        switch weight {
        case .medium: name = "Inter-Medium"
        case .semibold: name = "Inter-SemiBold"
        case .bold, .heavy, .black: name = "Inter-Bold"
        default: name = "Inter-Regular"
        }
        if UIFont(name: name, size: size) != nil { return .custom(name, size: size) }
        return .system(size: size, weight: weight)
    }

    static func logoFont(_ size: CGFloat) -> Font {
        UIFont(name: "SpaceGrotesk-Bold", size: size) != nil
            ? .custom("SpaceGrotesk-Bold", size: size)
            : .system(size: size, weight: .bold)
    }
}

extension Color {
    init(hex: UInt32, opacity: Double = 1) {
        self.init(.sRGB,
                  red: Double((hex >> 16) & 0xFF) / 255,
                  green: Double((hex >> 8) & 0xFF) / 255,
                  blue: Double(hex & 0xFF) / 255,
                  opacity: opacity)
    }
}
