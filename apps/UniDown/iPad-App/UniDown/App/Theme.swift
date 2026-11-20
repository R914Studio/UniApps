import SwiftUI
import UIKit

/// Colours, gradients and fonts from static/styles.css.
enum Theme {
    static let bg = Color(hex: 0x0B0B14)
    static let panel = Color.white.opacity(0.05)
    static let panel2 = Color.white.opacity(0.08)
    static let border = Color.white.opacity(0.10)
    static let text = Color(hex: 0xF3F3F8)
    static let muted = Color(hex: 0xA3A3B8)
    static let faint = Color(hex: 0x6F6F86)
    static let accent = Color(hex: 0x7C5CFF)
    static let accent2 = Color(hex: 0xFF4FD8)
    static let accent3 = Color(hex: 0xFFB84F)
    static let danger = Color(hex: 0xFF6B81)
    static let thumbBG = Color(hex: 0x15151F)
    static let radius: CGFloat = 18

    static let tiktok = Color(hex: 0x25F4EE)
    static let instagram = Color(hex: 0xE1306C)
    static let facebook = Color(hex: 0x1877F2)
    static let x = Color(hex: 0xE7E9EA)
    static let snapchat = Color(hex: 0xFFFC00)
    static let youtube = Color(hex: 0xFF0033)
    static let pinterest = Color(hex: 0xE60023)

    /// linear-gradient(120deg, accent, accent-2 55%, accent-3)
    static let gradient = LinearGradient(
        stops: [.init(color: accent, location: 0), .init(color: accent2, location: 0.55), .init(color: accent3, location: 1)],
        startPoint: UnitPoint(x: 0.0, y: 0.21), endPoint: UnitPoint(x: 1.0, y: 0.79))
    static let success = LinearGradient(colors: [Color(hex: 0x22C55E), Color(hex: 0x10B981)],
                                        startPoint: UnitPoint(x: 0, y: 0.21), endPoint: UnitPoint(x: 1, y: 0.79))
    static let failure = LinearGradient(colors: [Color(hex: 0xEF4444), Color(hex: 0xF43F5E)],
                                        startPoint: UnitPoint(x: 0, y: 0.21), endPoint: UnitPoint(x: 1, y: 0.79))
    /// Logo gradient (SVG #lg: diagonal, accent → accent-2 → accent-3)
    static let logoGradient = LinearGradient(colors: [accent, accent2, accent3],
                                             startPoint: .topLeading, endPoint: .bottomTrailing)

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
