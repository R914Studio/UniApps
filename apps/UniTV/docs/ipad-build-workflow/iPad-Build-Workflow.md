# Workflow: building a native iPad app without a Mac (cloud build + sideload)

## Constraints
- The user has no Mac. All compiling, testing and packaging runs on GitHub Actions macOS runners.
- Swift Playgrounds on the iPad was tried and failed, so don't rely on it.
- The user installs the result on their iPad with **Sideloadly** (Windows) and a free Apple ID.
- Write native **Swift/SwiftUI**, not Flutter or React Native. Target iOS 17, iPad only.
- The app must talk directly to the external services it needs, with no dependency on the user's PC or a VPN.

## 1. Study the existing app first
- Read the existing code and list every screen, feature, setting and API call.
- The iPad app is a faithful replica first. Touch optimisation comes after.
- Ask the user only about things that are truly ambiguous, such as orientation priority. (Here landscape mattered most; rotation was a bonus.)

## 2. Project setup, with no .xcodeproj in the repo
- Describe the project in `iPad-App/project.yml` for **XcodeGen**: app target, unit-test target, Swift packages, Info.plist properties and bundle ID (e.g. `com.<user>.<app>`).
- Info.plist essentials:
  - `NSAppTransportSecurity/NSAllowsArbitraryLoads` if any service uses plain http.
  - `UIBackgroundModes` if you need background audio or downloads.
  - The iPad orientations.
- Folder layout: `iPad-App/<App>/Data` (models, networking, persistence), `App` (one `ObservableObject` model holding app state), `Views`, `Assets.xcassets` (AppIcon plus logo), and `iPad-App/<App>Tests`.

## 3. Build order
1. Data layer: API client, parsing, caching and settings. Write XCTests for parsing and logic, using sample payloads.
2. App state model.
3. Views, screen by screen, matching the original layout and colours.
4. A **demo mode**: launch arguments such as `-AppDemo -AppScreen <name>` load mock data, so CI can screenshot every screen without real credentials.

## 4. CI workflow (`.github/workflows/ios.yml`, `runs-on: macos-15`)
- `brew install xcodegen` → `cd iPad-App && xcodegen generate`
- `xcodebuild test -scheme <App> -destination 'platform=iOS Simulator,name=iPad Pro 13-inch (M4)'`
  - Don't use `-quiet`: it hides the results. Grep the log for `Executed` / `TEST SUCCEEDED`.
- Screenshots:
  - Boot the simulator, install the app, and launch it once per screen with the demo arguments.
  - Take each with `xcrun simctl io booted screenshot`.
  - Upload them as an artifact.
  - The simulator stays in portrait. For landscape shots, the demo mode lays the UI out at landscape size rotated 90°, and the PNG is rotated back with Python/PIL.
- Unsigned IPA:
  1. Build with `xcodebuild build -sdk iphoneos -configuration Release CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO`.
  2. Copy `<App>.app` into a `Payload/` folder.
  3. `zip -r <App>.ipa Payload`.
  4. Upload it as an artifact. Sideloadly signs it with the user's Apple ID.

## 5. Iteration loop
1. Edit the code, then commit and push. Each run takes about 4 minutes.
2. `gh run watch`, then `gh run download` for the screenshots and the IPA.
3. **Look at the screenshots yourself** to verify layout and sizing before handing anything over.
4. Put the IPA in a gitignored folder in the repo (e.g. `iPad-App/iPad-Install/`). Tell the user to install it with Sideloadly.
5. The user tests on the device and reports issues. Fix and repeat.
- Free-account installs expire after 7 days, so the user re-sideloads.

## 6. Device testing and touch polish
- Some things can't be verified in the cloud simulator: real network, picture-in-picture, background tasks, performance and gestures. Say so plainly and give the user a short test checklist.
- Touch polish:
  - Tap targets of at least 44 pt.
  - Swipe gestures and haptics.
  - No hover-only or keyboard-only controls. Every desktop shortcut needs an on-screen equivalent.
- Check every screen in both orientations, and every transition between screens.
- Use `.transition(.opacity)` overlays instead of `fullScreenCover`, because the cover's slide animation looks wrong for in-app screen changes.
