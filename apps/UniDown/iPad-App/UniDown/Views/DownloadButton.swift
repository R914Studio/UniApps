import SwiftUI

/// The .dl button: gradient (or outline) with a bottom progress bar, plus
/// green "Saved ✓" and red "Failed, retry" states.
struct DownloadButton: View {
    enum Style { case card, outline }

    let state: ButtonState
    let idleLabel: String
    let style: Style
    let action: () -> Void

    @State private var sweep = false

    var body: some View {
        Button(action: action) {
            Text(label)
                .font(Theme.inter(style == .card ? 15.2 : 14.7, .semibold))
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .padding(.horizontal, style == .card ? 12 : 18)
                .frame(maxWidth: style == .card ? .infinity : nil, minHeight: 44)
                .overlay(alignment: .bottom) { progressBar }
                .contentTransition(.numericText())
        }
        .buttonStyle(GradientButtonStyle(fill: fill, cornerRadius: 12, outlined: style == .outline && state == .idle))
        .disabled(state.isBusy)
        .animation(.easeOut(duration: 0.2), value: state)
        .accessibilityValue(state.isBusy ? label : "")
    }

    private var label: String {
        switch state {
        case .idle: return idleLabel
        case let .busy(text, _): return text
        case let .done(text), let .failed(text): return text
        }
    }

    private var fill: AnyShapeStyle {
        switch state {
        case .done: return AnyShapeStyle(Theme.success)
        case .failed: return AnyShapeStyle(Theme.failure)
        case .idle, .busy:
            return style == .card ? AnyShapeStyle(Theme.gradient) : AnyShapeStyle(Theme.panel2)
        }
    }

    @ViewBuilder
    private var progressBar: some View {
        if case let .busy(_, fraction) = state {
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Rectangle().fill(Color.white.opacity(0.15))
                    if let fraction {
                        Rectangle().fill(Color.white)
                            .frame(width: g.size.width * fraction)
                            .animation(.easeOut(duration: 0.2), value: fraction)
                    } else {
                        // indeterminate: a 35% bar sweeping across
                        Rectangle().fill(Color.white)
                            .frame(width: g.size.width * 0.35)
                            .offset(x: sweep ? g.size.width : -g.size.width * 0.35)
                            .onAppear {
                                sweep = false
                                withAnimation(.easeInOut(duration: 1.1).repeatForever(autoreverses: false)) { sweep = true }
                            }
                    }
                }
            }
            .frame(height: 3)
            .clipped()
        }
    }
}
