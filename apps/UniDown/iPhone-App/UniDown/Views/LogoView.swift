import SwiftUI
import UIKit

/// The UNIDOWN wordmark, drawn from the same geometry as the web logo SVG
/// (viewBox -4 0 532 120): "UNID", an "O" that is a download button, "WN".
/// Colours: "UNI" and the "O" in gold, the other letters in ivory (UniApps family rule).
struct LogoView: View {
    private static let box = CGSize(width: 532, height: 120)
    private static let fontSize: CGFloat = 104

    var body: some View {
        GeometryReader { geo in
            let scale = geo.size.width / Self.box.width
            ZStack(alignment: .topLeading) {
                artwork.blur(radius: 6).opacity(0.5)  // feGaussianBlur glow
                artwork
            }
            .frame(width: Self.box.width, height: Self.box.height, alignment: .topLeading)
            .scaleEffect(scale, anchor: .topLeading)
        }
        .aspectRatio(Self.box.width / Self.box.height, contentMode: .fit)
        .accessibilityElement(children: .ignore)
    }

    /// Distance from the top of a Text frame to its baseline.
    private static var ascender: CGFloat {
        (UIFont(name: "SpaceGrotesk-Bold", size: fontSize) ?? .systemFont(ofSize: fontSize, weight: .bold)).ascender
    }

    private var artwork: some View {
        ZStack(alignment: .topLeading) {
            word("UNI", x: 0, Theme.logoGradient)
            word("D", x: Self.dX, Theme.text)
            // the "O" is a download button
            Circle()
                .stroke(Theme.logoGradient, lineWidth: 15)
                .frame(width: 84, height: 84)
                .position(x: 4 + 300, y: 58)
            Path { p in
                p.move(to: CGPoint(x: 0, y: -20)); p.addLine(to: CGPoint(x: 0, y: 14))
                p.move(to: CGPoint(x: -14, y: 1)); p.addLine(to: CGPoint(x: 0, y: 15)); p.addLine(to: CGPoint(x: 14, y: 1))
            }
            .stroke(Theme.logoGradient, style: StrokeStyle(lineWidth: 10, lineCap: .round, lineJoin: .round))
            .frame(width: 28, height: 35)
            .offset(x: 4 + 300, y: 58)  // Path coordinates are relative to the circle centre
            word("WN", x: 352, Theme.text)
        }
        .frame(width: Self.box.width, height: Self.box.height, alignment: .topLeading)
    }

    /// Where the "D" starts: right after "UNI" in the logo font.
    private static var dX: CGFloat {
        let font = UIFont(name: "SpaceGrotesk-Bold", size: fontSize) ?? .systemFont(ofSize: fontSize, weight: .bold)
        return ("UNI" as NSString).size(withAttributes: [.font: font, .kern: 2]).width
    }

    private func word<S: ShapeStyle>(_ text: String, x: CGFloat, _ style: S) -> some View {
        Text(text)
            .font(Theme.logoFont(Self.fontSize))
            .tracking(2)
            .fixedSize()
            .foregroundStyle(style)
            .offset(x: 4 + x, y: 96 - Self.ascender)
    }
}
