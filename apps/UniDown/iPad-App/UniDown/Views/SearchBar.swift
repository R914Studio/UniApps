import SwiftUI

/// The link box: icon, text field, Paste / ✕ and the gradient "Check link" button.
struct SearchBar: View {
    @EnvironmentObject private var model: AppModel
    @FocusState private var focused: Bool
    @State private var previous = ""

    var body: some View {
        HStack(spacing: 10) {
            HStack(spacing: 6) {
                Image(systemName: "link")
                    .font(.system(size: 17, weight: .semibold))
                    .foregroundStyle(Theme.muted)
                    .frame(width: 20, height: 20)
                    .accessibilityHidden(true)

                TextField("", text: $model.input,
                          prompt: Text("Paste any webpage, image, video or social link…").foregroundColor(Theme.faint))
                    .font(Theme.inter(16.3))
                    .foregroundStyle(Theme.text)
                    .keyboardType(.URL)
                    .textContentType(.URL)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .submitLabel(.go)
                    .focused($focused)
                    .padding(.vertical, 14)
                    .padding(.horizontal, 4)
                    .frame(minHeight: 52)
                    .onSubmit(submit)
                    .onChange(of: model.input) { old, new in model.inputChanged(from: old, to: new) }
                    .accessibilityLabel("Webpage or media URL")

                if model.input.isEmpty {
                    Button("Paste") {
                        model.pasteFromClipboard()
                    }
                    .buttonStyle(GhostButtonStyle())
                    .accessibilityHint("Paste a link from the clipboard and check it")
                } else {
                    Button {
                        model.clear()
                        focused = false
                    } label: {
                        Text("✕").font(Theme.inter(14.4))
                    }
                    .buttonStyle(GhostButtonStyle())
                    .accessibilityLabel("Clear")
                }
            }
            .padding(.leading, 14)
            .padding(.trailing, 6)

            Button(action: submit) {
                HStack(spacing: 8) {
                    Text("Check link")
                        .opacity(model.isLoading ? 0.8 : 1)
                    if model.isLoading {
                        ProgressView()
                            .progressViewStyle(.circular)
                            .tint(.white)
                            .controlSize(.small)
                    }
                }
                .font(Theme.inter(16, .semibold))
                .padding(.horizontal, 26)
                .frame(minHeight: 52)
            }
            .buttonStyle(GradientButtonStyle(fill: AnyShapeStyle(Theme.gradient)))
            .disabled(model.isLoading)
        }
        .padding(8)
        .background(
            RoundedRectangle(cornerRadius: Theme.radius + 6, style: .continuous)
                .fill(.ultraThinMaterial.opacity(0.35))
                .background(RoundedRectangle(cornerRadius: Theme.radius + 6, style: .continuous).fill(Theme.panel))
        )
        .overlay(
            RoundedRectangle(cornerRadius: Theme.radius + 6, style: .continuous)
                .stroke(focused ? Theme.accent.opacity(0.6) : Theme.border, lineWidth: 1)
        )
        .background(
            RoundedRectangle(cornerRadius: Theme.radius + 6 + 4, style: .continuous)
                .stroke(Theme.accent.opacity(focused ? 0.15 : 0), lineWidth: 8)
                .padding(-4)
        )
        .shadow(color: .black.opacity(0.35), radius: 30, y: 20)
        .contentShape(Rectangle())
        .onTapGesture { focused = true }
        .animation(.easeOut(duration: 0.15), value: focused)
    }

    private func submit() {
        focused = false  // close the keyboard once the link is submitted
        model.analyze(model.input)
    }
}

/// .ghost: transparent text button that lights up when pressed.
struct GhostButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(Theme.inter(14.4))
            .foregroundStyle(configuration.isPressed ? Theme.text : Theme.muted)
            .padding(.horizontal, 12)
            .frame(minWidth: 44, minHeight: 44)
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(configuration.isPressed ? Theme.panel2 : .clear)
            )
            .contentShape(Rectangle())
    }
}

/// .primary: gradient pill with press feedback.
struct GradientButtonStyle: ButtonStyle {
    var fill: AnyShapeStyle
    var cornerRadius: CGFloat = Theme.radius
    var outlined = false
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(.white)
            .background(
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous).fill(fill)
            )
            .overlay(
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                    .stroke(outlined ? Theme.border : .clear, lineWidth: 1)
            )
            .clipShape(RoundedRectangle(cornerRadius: cornerRadius, style: .continuous))
            .brightness(configuration.isPressed ? 0.06 : 0)
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .saturation(isEnabled ? 1 : 0.6)
            .opacity(isEnabled ? 1 : 0.85)
            .animation(.easeOut(duration: 0.15), value: configuration.isPressed)
            .contentShape(Rectangle())
    }
}
