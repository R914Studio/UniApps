import SwiftUI

/// The .dl button: primary style (or plain raised) with a bottom progress
/// bar, plus "Saved ✓" (gold.deep) and "Failed, retry" (gold-outlined) states.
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
        .buttonStyle(look)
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

    private var look: PrimaryButtonStyle {
        switch state {
        case .done: return PrimaryButtonStyle(fill: Theme.accentDeep, label: Theme.text, outline: nil)
        case .failed: return PrimaryButtonStyle(fill: Theme.panel2, label: Theme.accentBright, outline: Theme.accentDeep)
        case .idle, .busy:
            return style == .card ? PrimaryButtonStyle() : PrimaryButtonStyle(label: Theme.text, outline: nil)
        }
    }

    @ViewBuilder
    private var progressBar: some View {
        if case let .busy(_, fraction) = state {
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Rectangle().fill(Theme.bg.opacity(0.4))
                    if let fraction {
                        Rectangle().fill(Theme.accentBright)
                            .frame(width: g.size.width * fraction)
                            .animation(.easeOut(duration: 0.2), value: fraction)
                    } else {
                        // indeterminate: a 35% bar sweeping across
                        Rectangle().fill(Theme.accentBright)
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
