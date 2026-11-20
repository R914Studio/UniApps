import SwiftUI

/// The single UNIDOWN screen: logo, link box, status, results (mirrors static/index.html).
struct ContentView: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        ZStack {
            BackgroundView()
            GeometryReader { geo in
                ScrollView {
                    VStack(spacing: 0) {
                        VStack(spacing: 0) {
                            LogoView()
                                .frame(width: min(340, geo.size.width * 0.72))
                                .padding(.bottom, 14)
                                .accessibilityLabel("UNIDOWN")

                            SearchBar()

                            Text(model.status.isEmpty ? " " : model.status)
                                .font(Theme.inter(14.7))
                                .foregroundStyle(model.statusIsError ? Theme.danger : Theme.muted)
                                .multilineTextAlignment(.center)
                                .frame(maxWidth: .infinity, minHeight: 22)
                                .padding(.top, 8)
                                .animation(nil, value: model.status)
                                .accessibilityAddTraits(.updatesFrequently)

                            if model.isLoading {
                                SkeletonView()
                                    .padding(.top, 8)
                                    .transition(.opacity)
                            } else if let result = model.result {
                                ResultsView(result: result)
                                    .padding(.top, 8)
                                    .transition(.opacity.combined(with: .offset(y: 10)))
                            }
                        }
                        .frame(maxWidth: 1080)
                        .padding(.horizontal, 12)
                        .padding(.top, 18)
                        .padding(.bottom, 12)

                        Spacer(minLength: 0)

                        Text("UNIDOWN · For personal use. Only download content you have the right to save.")
                            .font(Theme.inter(12))
                            .foregroundStyle(Theme.faint)
                            .multilineTextAlignment(.center)
                            .padding(.horizontal, 16)
                            .padding(.top, 10)
                            .padding(.bottom, 14)
                    }
                    .frame(maxWidth: .infinity, minHeight: geo.size.height)
                    .animation(.easeOut(duration: 0.35), value: model.result)
                    .animation(.easeOut(duration: 0.2), value: model.isLoading)
                }
                .scrollDismissesKeyboard(.interactively)
            }
        }
        .foregroundStyle(Theme.text)
    }
}

/// Three slowly floating, blurred colour orbs (the .bg / .orb layer).
struct BackgroundView: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var drift = false

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .topLeading) {
                Theme.bg
                orb(Theme.accent, size: 520, opacity: 0.35)
                    .position(x: -120 + 260, y: -160 + 260)
                    .offset(drift ? CGSize(width: 40, height: 30) : .zero)
                    .scaleEffect(drift ? 1.08 : 1)
                orb(Theme.accent2, size: 460, opacity: 0.35)
                    .position(x: geo.size.width + 100 - 230, y: geo.size.height + 180 - 230)
                    .offset(drift ? .zero : CGSize(width: 40, height: 30))
                orb(Theme.accent3, size: 340, opacity: 0.18)
                    .position(x: geo.size.width * 0.55 + 170, y: geo.size.height * 0.40 + 170)
                    .offset(drift ? CGSize(width: 20, height: 15) : CGSize(width: -20, height: -15))
            }
        }
        .ignoresSafeArea()
        .allowsHitTesting(false)
        .onAppear {
            guard !reduceMotion, !LaunchOptions.isDemo else { return }
            withAnimation(.easeInOut(duration: 9).repeatForever(autoreverses: true)) { drift = true }
        }
    }

    private func orb(_ color: Color, size: CGFloat, opacity: Double) -> some View {
        Circle()
            .fill(color)
            .frame(width: size, height: size)
            .blur(radius: 90)
            .opacity(opacity)
    }
}

/// Shimmering placeholder while a link is being checked.
struct SkeletonView: View {
    @State private var phase: CGFloat = -1

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            GeometryReader { g in
                VStack(alignment: .leading, spacing: 0) {
                    bar.frame(width: g.size.width * 0.4, height: 16).padding(.bottom, 10)
                    bar.frame(width: g.size.width * 0.7, height: 16)
                }
            }
            .frame(height: 42)
            .padding(.bottom, 20)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 200), spacing: 12)], spacing: 12) {
                ForEach(0..<3, id: \.self) { _ in
                    bar.aspectRatio(1 / 1.3, contentMode: .fit)
                        .clipShape(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous))
                }
            }
        }
        .onAppear {
            withAnimation(.linear(duration: 1.4).repeatForever(autoreverses: false)) { phase = 1 }
        }
        .accessibilityHidden(true)
    }

    private var bar: some View {
        RoundedRectangle(cornerRadius: 10, style: .continuous)
            .fill(Theme.panel)
            .overlay(
                GeometryReader { g in
                    LinearGradient(colors: [Theme.panel, Theme.panel2, Theme.panel],
                                   startPoint: .leading, endPoint: .trailing)
                        .frame(width: g.size.width)
                        .offset(x: phase * g.size.width)
                }
                .clipped()
            )
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}
