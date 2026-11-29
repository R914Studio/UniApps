import SwiftUI

/// Lets iOS hand finished background downloads to the app.
final class AppDelegate: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String,
                     completionHandler: @escaping () -> Void) {
        DownloadManager.shared.backgroundCompletion = completionHandler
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
    @EnvironmentObject var model: AppModel

    var body: some View {
        if model.demo && !ProcessInfo.processInfo.arguments.contains("-UNITVPortrait") {
            // Screenshots on the cloud Mac (whose simulator stays upright):
            // lay out at landscape size, drawn turned; the picture is turned back.
            GeometryReader { geo in
                AppScreen()
                    .frame(width: geo.size.height, height: geo.size.width)
                    .rotationEffect(.degrees(90))
                    .position(x: geo.size.width / 2, y: geo.size.height / 2)
            }
            .ignoresSafeArea()
        } else {
            AppScreen()
        }
    }
}

struct AppScreen: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        ZStack {
            Theme.bg.ignoresSafeArea()
            GeometryReader { geo in
                VStack(spacing: 0) {
                    HeaderView(wide: geo.size.width > 1100)
                    Rectangle().fill(Theme.line).frame(height: 1)
                    content
                        .padding(.horizontal, 22)
                        .padding(.top, 18)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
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
                    .font(.system(size: 18)).foregroundStyle(Theme.muted)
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

/// Logo, tabs, what's playing, search, Reload and Settings. The search
/// button opens the search bar under them.
struct HeaderView: View {
    @EnvironmentObject var model: AppModel
    let wide: Bool

    var body: some View {
        VStack(spacing: 12) {
                HStack(spacing: 16) {
                    Image("Logo").resizable().scaledToFit().frame(height: 34)
                        .onTapGesture { model.tab = .quick }
                    TabBar()
                    Spacer(minLength: 8)
                    HeaderStatus().frame(maxWidth: 260, alignment: .trailing)
                    if model.loading { ProgressView() }
                    SearchButton()
                    AppButton(icon: "arrow.clockwise", enabled: !model.loading && model.settings.hasCredentials) {
                        model.reload(force: true)
                    }
                    .accessibilityLabel("Reload")
                    AppButton(icon: "slider.horizontal.3") { model.showSettings = true }
                        .accessibilityLabel("Settings")
                }
                if model.searchOpen {
                    SearchBar().transition(.move(edge: .top).combined(with: .opacity))
                }
        }
        .padding(.horizontal, 22)
        .padding(.vertical, 12)
        .background(Theme.bg)
    }
}

struct TabBar: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        HStack(spacing: 4) {
            ForEach(Tab.allCases) { tab in
                let on = model.tab == tab && !model.playerPage
                Button {
                    model.tab = tab
                    model.playerPage = false
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: on && tab == .quick ? "star.fill" : tab.icon)
                        Text(tab.label).lineLimit(1)
                    }
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(on ? Theme.accent : Theme.muted)
                    .padding(.horizontal, 16)
                    .frame(height: 44)
                    .background(RoundedRectangle(cornerRadius: 9).fill(on ? Theme.accentSoft : Color.clear))
                    .contentShape(Rectangle())
                }
                .buttonStyle(PressStyle())
            }
        }
        .padding(4)
        .sensoryFeedback(.selection, trigger: model.tab)
        .background(RoundedRectangle(cornerRadius: 12).fill(Theme.surface))
        .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Theme.lineStrong))
        .fixedSize()
    }
}

/// "Playing <name>" (tap to see it), or the connection status.
struct HeaderStatus: View {
    @EnvironmentObject var model: AppModel

    var body: some View {
        if model.reconnecting {
            Text("Disconnected. Trying again…").font(.system(size: 13)).foregroundStyle(Theme.live).lineLimit(1)
        } else if let now = model.now, !now.preview {
            Button {
                if model.tab != .quick { model.playerPage = true }
            } label: {
                (Text("Playing ").foregroundColor(Theme.muted) + Text(now.title).foregroundColor(Theme.text).bold())
                    .font(.system(size: 13)).lineLimit(1)
            }
            .buttonStyle(.plain)
        } else {
            Text(model.status).font(.system(size: 13)).foregroundStyle(Theme.muted).lineLimit(1)
        }
    }
}
