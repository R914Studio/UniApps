import SwiftUI

@main
struct UniDownApp: App {
    @StateObject private var model = AppModel(
        engine: LaunchOptions.isDemo ? DemoEngine() : PythonEngine.shared)

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(model)
                .preferredColorScheme(.dark)
                .onAppear {
                    if LaunchOptions.isDemo { model.applyDemoScreen(LaunchOptions.screen) }
                    if LaunchOptions.isSmoke { SmokeTest.run() }
                }
                // unidown://open?url=<link>  (like the web app's ?url= deep link)
                .onOpenURL { url in
                    guard let link = URLComponents(url: url, resolvingAgainstBaseURL: false)?
                        .queryItems?.first(where: { $0.name == "url" })?.value, !link.isEmpty else { return }
                    model.input = link
                    model.analyze(link)
                }
        }
    }
}

/// In landscape demo mode the UI is laid out at landscape size and rotated, so the
/// portrait-only CI simulator can screenshot it (the PNG is rotated back afterwards).
struct RootView: View {
    var body: some View {
        if LaunchOptions.isLandscapeDemo {
            GeometryReader { geo in
                ContentView()
                    .frame(width: geo.size.height, height: geo.size.width)
                    .rotationEffect(.degrees(90))
                    .position(x: geo.size.width / 2, y: geo.size.height / 2)
            }
            .ignoresSafeArea()
        } else {
            ContentView()
        }
    }
}
