import SwiftUI

// Colors and shared controls of the app's look (dark, pink accent from the
// logo). Port of the Windows app's theme.rs.

extension Color {
    init(hex: UInt32, alpha: Double = 1) {
        self.init(.sRGB, red: Double(hex >> 16 & 0xFF) / 255, green: Double(hex >> 8 & 0xFF) / 255,
                  blue: Double(hex & 0xFF) / 255, opacity: alpha)
    }
}

enum Theme {
    static let bg = Color(hex: 0x0E0F12)
    /// Header and side panels.
    static let surface = Color(hex: 0x121419)
    /// Cards: the player, lists, dialogs.
    static let card = Color(hex: 0x16181D)
    static let raised = Color(hex: 0x1F2229)
    static let line = Color(hex: 0x22252C)
    static let lineStrong = Color(hex: 0x2A2E37)
    static let lineStronger = Color(hex: 0x3A3F4A)
    static let text = Color(hex: 0xECEEF2)
    static let muted = Color(hex: 0x9AA1AE)
    static let disabled = Color(hex: 0x5A606C)
    /// The pink at the middle of the logo's purple -> pink -> orange gradient.
    static let accent = Color(hex: 0xF052D8)
    static let accentHover = Color(hex: 0xFF7AE2)
    /// Darker pink fill for selected chips, tabs and rows.
    static let accentSoft = Color(hex: 0x321634)
    static let selectedLine = Color(hex: 0x5E2C63)
    static let live = Color(hex: 0xD92D33)

    /// Muted tile colors for channel initials and posters still loading.
    private static let placeholders: [Color] = [
        Color(hex: 0x3D2233), Color(hex: 0x223048), Color(hex: 0x3A3322), Color(hex: 0x203A34),
        Color(hex: 0x3E2626), Color(hex: 0x2E2A48), Color(hex: 0x2E3824),
    ]

    /// A placeholder color that stays the same for the same `seed`.
    static func placeholder(_ seed: String) -> Color {
        placeholders[Int(fnv64(seed) % UInt64(placeholders.count))]
    }
}

/// Smallest comfortable touch target.
let touchSize: CGFloat = 44

/// Rounded button: dark with a border (`.outline`), lighter fill (`.soft`),
/// or only a background when pressed (`.ghost`). No label = square icon button.
struct AppButton: View {
    enum Kind { case outline, soft, ghost }
    var kind = Kind.outline
    var icon: String?
    var label = ""
    var trailingIcon: String?
    var height: CGFloat = touchSize
    var enabled = true
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 7) {
                if let icon { Image(systemName: icon).font(.system(size: 15, weight: .semibold)) }
                if !label.isEmpty { Text(label).font(.system(size: height < 40 ? 13 : 15, weight: .semibold)).lineLimit(1).fixedSize() }
                if let trailingIcon { Image(systemName: trailingIcon).font(.system(size: 15, weight: .semibold)) }
            }
            .foregroundStyle(enabled ? Theme.text : Theme.disabled)
            .padding(.horizontal, label.isEmpty ? 0 : 14)
            .frame(minWidth: height, minHeight: height)
            .background(
                RoundedRectangle(cornerRadius: height < 40 ? 8 : 10)
                    .fill(kind == .soft ? Theme.raised : kind == .outline ? Theme.card : Color.clear)
            )
            .overlay(
                RoundedRectangle(cornerRadius: height < 40 ? 8 : 10)
                    .strokeBorder(kind == .outline ? Theme.lineStrong : Color.clear)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .disabled(!enabled)
    }
}

/// Dims a little while pressed.
struct PressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .opacity(configuration.isPressed ? 0.7 : 1)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

/// A filled pink button (Watch, Play, Resume).
struct AccentButton: View {
    var icon: String? = "play.fill"
    let label: String
    var height: CGFloat = 48
    var enabled = true
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                if let icon { Image(systemName: icon).font(.system(size: 14, weight: .bold)) }
                Text(label).font(.system(size: 16, weight: .semibold)).lineLimit(1)
            }
            .foregroundStyle(enabled ? Theme.bg : Theme.disabled)
            .padding(.horizontal, 22)
            .frame(maxWidth: .infinity, minHeight: height)
            .background(RoundedRectangle(cornerRadius: 10).fill(enabled ? Theme.accent : Theme.raised))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .disabled(!enabled)
    }
}

/// A pill to pick a filter (categories, seasons); pink while `on`.
struct Chip: View {
    let label: String
    let on: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(label)
                .font(.system(size: 14, weight: .semibold))
                .foregroundStyle(on ? Theme.accent : Theme.text)
                .lineLimit(1)
                .padding(.horizontal, 16)
                .frame(height: 40)
                .background(Capsule().fill(on ? Theme.accentSoft : Theme.card))
                .overlay(Capsule().strokeBorder(on ? Theme.selectedLine : Theme.lineStrong))
                .contentShape(Capsule())
        }
        .buttonStyle(PressStyle())
    }
}

/// A small rounded label, e.g. "★ 7.8", "NEW EP", "LIVE".
struct Badge: View {
    let text: String
    var fill = Color.black.opacity(0.85)
    var color = Color.white

    var body: some View {
        Text(text)
            .font(.system(size: 11, weight: .bold))
            .foregroundStyle(color)
            .padding(.horizontal, 7)
            .padding(.vertical, 3)
            .background(RoundedRectangle(cornerRadius: 5).fill(fill))
    }
}

/// A thin progress bar: pink up to `fraction`.
struct ProgressLine: View {
    let fraction: Double
    var height: CGFloat = 3

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Capsule().fill(Theme.lineStrong)
                Capsule().fill(Theme.accent).frame(width: geo.size.width * min(max(fraction, 0), 1))
            }
        }
        .frame(height: height)
    }
}

/// A star toggle (favourite).
struct StarButton: View {
    let on: Bool
    var size: CGFloat = touchSize
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: on ? "star.fill" : "star")
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(on ? Theme.accent : Theme.muted)
                .frame(width: size, height: size)
                .contentShape(Rectangle())
                .symbolEffect(.bounce, value: on)
        }
        .buttonStyle(PressStyle())
        .sensoryFeedback(.impact(weight: .light), trigger: on)
        .accessibilityLabel(on ? "Remove from favourites" : "Add to favourites")
    }
}

/// A section title with an optional count pill after it.
struct SectionTitle: View {
    let title: String
    var count: Int?

    var body: some View {
        HStack(spacing: 12) {
            Text(title).font(.system(size: 21, weight: .bold)).foregroundStyle(Theme.text).lineLimit(1)
            if let count {
                Text(group(count))
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(Theme.muted)
                    .padding(.horizontal, 9)
                    .frame(height: 22)
                    .background(Capsule().fill(Theme.raised))
            }
        }
    }
}

/// Up to two letters for a channel tile: "MBC 1" -> "M1", "Al Jazeera" -> "AJ".
func initials(_ name: String) -> String {
    String(name.split(whereSeparator: \.isWhitespace).compactMap { $0.first(where: { $0.isLetter || $0.isNumber }) }.prefix(2)).uppercased()
}

/// "1h 10m" or "42 min".
func formatMinutes(_ secs: Double) -> String {
    let m = Int((max(secs, 0) / 60).rounded())
    return m >= 60 ? String(format: "%dh %02dm", m / 60, m % 60) : "\(m) min"
}

/// "m:ss" or "h:mm:ss".
func formatDuration(_ secs: Double) -> String {
    let t = Int(max(secs, 0).rounded())
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60)
    return h > 0 ? String(format: "%d:%02d:%02d", h, m, s) : String(format: "%d:%02d", m, s)
}

/// Local time of a Unix timestamp: "19:42".
func clock(_ t: Int) -> String {
    let f = DateFormatter()
    f.dateFormat = "HH:mm"
    return f.string(from: Date(timeIntervalSince1970: TimeInterval(t)))
}

/// "Today", "Yesterday", "Tomorrow", or "Mon 17".
func dayLabel(_ t: Int) -> String {
    let date = Date(timeIntervalSince1970: TimeInterval(t))
    let cal = Calendar.current
    if cal.isDateInToday(date) { return "Today" }
    if cal.isDateInYesterday(date) { return "Yesterday" }
    if cal.isDateInTomorrow(date) { return "Tomorrow" }
    let f = DateFormatter()
    f.dateFormat = "EEE d"
    return f.string(from: date)
}
