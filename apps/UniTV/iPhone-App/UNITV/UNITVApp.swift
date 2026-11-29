import SwiftUI

/// Lets iOS hand finished background downloads to the app, and keeps the
/// app upright except in full screen.
final class AppDelegate: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String,
                     completionHandler: @escaping () -> Void) {
        DownloadManager.shared.backgroundCompletion = completionHandler
    }

    func application(_ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        Orientation.allowed
    }
}

/// The phone app is laid out upright; full screen turns the video sideways.
@MainActor
enum Orientation {
    static var allowed: UIInterfaceOrientationMask = .portrait

    static func landscape(_ on: Bool) {
        allowed = on ? .landscape : .portrait
        guard let scene = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }).first else { return }
        scene.windows.first?.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
        scene.requestGeometryUpdate(.iOS(interfaceOrientations: allowed)) { _ in }
    }
}

@main
struct UNITVApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @StateObject private var model = AppModel()

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(model)
                .environmentObject(model.player)
                .environmentObject(model.downloads)
                .preferredColorScheme(.dark)
                .tint(Theme.accent)
        }
    }
}

struct RootView: View {
    var body: some View { AppScreen() }
}

/// Side margin of the tabs' content.
let pagePadding: CGFloat = 14

struct AppScreen: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        ZStack {
            Theme.bg.ignoresSafeArea()
            VStack(spacing: 0) {
                HeaderView()
                Rectangle().fill(Theme.line).frame(height: 1)
                content
                    .padding(.horizontal, pagePadding)
                    .padding(.top, 12)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                TabBar()
            }
            // Full screen covers everything, tabs included. A quick fade,
            // not the sliding of an iOS cover.
            if model.fullscreen {
                FullscreenPlayer()
                    .ignoresSafeArea()
                    .transition(.opacity)
                    .zIndex(1)
            }
        }
        .animation(.easeInOut(duration: 0.15), value: model.fullscreen)
        .sheet(isPresented: $model.showSettings) { SettingsView() }
    }

    @ViewBuilder private var content: some View {
        if model.catalog == nil && model.tab != .quick && model.tab != .downloads && !model.playerPage {
            VStack(spacing: 14) {
                if model.loading { ProgressView().controlSize(.large) }
                Text(model.loading ? "Loading your lists…" : "Connect in Settings to see your lists.")
                    .font(.system(size: 16)).foregroundStyle(Theme.muted)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if model.playerPage {
            PlayerPage()
        } else {
            switch model.tab {
            case .quick: QuickView()
            case .live: LiveView()
            case .movies: MoviesView()
            case .series: SeriesView()
            case .downloads: DownloadsView()
            }
        }
    }
}

/// Logo, what's playing, search, Reload and Settings. The search button
/// opens the search bar under them, with the keyboard up.
struct HeaderView: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        VStack(spacing: 10) {
            HStack(spacing: 10) {
                Image("Logo").resizable().scaledToFit().frame(height: 26)
                    .onTapGesture { model.tab = .quick }
                HeaderStatus().frame(maxWidth: .infinity, alignment: .leading)
                if model.loading { ProgressView() }
                SearchButton()
                AppButton(kind: .ghost, icon: "arrow.clockwise", enabled: !model.loading && model.settings.hasCredentials) {
                    model.reload(force: true)
                }
                .accessibilityLabel("Reload")
                AppButton(kind: .ghost, icon: "slider.horizontal.3") { model.showSettings = true }
                    .accessibilityLabel("Settings")
            }
            if model.searchOpen {
                SearchBar().transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .padding(.horizontal, pagePadding)
        .padding(.top, 4)
        .padding(.bottom, 10)
        .background(Theme.bg)
    }
}

/// The five tabs along the bottom, icon over a short label.
struct TabBar: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        VStack(spacing: 0) {
            Rectangle().fill(Theme.line).frame(height: 1)
            HStack(spacing: 0) {
                ForEach(Tab.allCases) { tab in
                    let on = model.tab == tab && !model.playerPage
                    Button {
                        model.tab = tab
                        model.playerPage = false
                    } label: {
                        VStack(spacing: 4) {
                            Image(systemName: on && tab == .quick ? "star.fill" : tab.icon)
                                .font(.system(size: 19, weight: .semibold))
                                .frame(height: 24)
                            Text(tab.shortLabel).font(.system(size: 10, weight: .semibold)).lineLimit(1)
                        }
                        .foregroundStyle(on ? Theme.accent : Theme.muted)
                        .frame(maxWidth: .infinity, minHeight: 52)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(PressStyle())
                    .accessibilityLabel(tab.label)
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            .padding(.horizontal, 6)
            .padding(.top, 4)
        }
        .background(Theme.surface.ignoresSafeArea(edges: .bottom))
        .sensoryFeedback(.selection, trigger: model.tab)
    }
}

extension Tab {
    /// The label under the tab bar's icon.
    var shortLabel: String { self == .quick ? "Quick" : label }
}

/// "Playing <name>" (tap to see it), or the connection status.
struct HeaderStatus: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        if model.reconnecting {
            Text("Disconnected. Trying again…").font(.system(size: 12)).foregroundStyle(Theme.live).lineLimit(1)
        } else if let now = model.now, !now.preview {
            Button {
                if model.tab != .quick { model.playerPage = true }
            } label: {
                (Text("Playing ").foregroundColor(Theme.muted) + Text(now.title).foregroundColor(Theme.text).bold())
                    .font(.system(size: 12)).lineLimit(1)
            }
            .buttonStyle(.plain)
        } else {
            Text(model.status).font(.system(size: 12)).foregroundStyle(Theme.muted).lineLimit(1)
        }
    }
}
