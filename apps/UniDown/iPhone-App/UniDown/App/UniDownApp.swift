import SwiftUI

@main
struct UniDownApp: App {
    @StateObject private var model = AppModel(
        engine: LaunchOptions.isDemo ? DemoEngine() : PythonEngine.shared)

    var body: some Scene {
        WindowGroup {
            ContentView()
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
