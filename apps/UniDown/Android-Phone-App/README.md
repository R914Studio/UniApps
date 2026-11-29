# UniDown for Android phones (native app)

The **Android phone version** of UniDown: the Android tablet app laid out like the iPhone app, for a phone held upright (two cards a row, "Check link" under the link box, portrait only). It works on its own without the PC server, and its id (`com.r914studio.unidown.phone`) lets it sit beside the tablet version.

## How it works

| Part | iPad version | Android version |
|---|---|---|
| UI | SwiftUI | Jetpack Compose (`app/src/main/java/com/r914studio/unidown`), same layout and colours |
| Extraction | `Web-App/app/extractors.py`, `web_media.py` in an embedded Python | **The same files**, copied in at build time, in Python 3.13 (Chaquopy) |
| Bridge | `iPad-App/python/unidown_bridge.py` | **The same file** |
| yt-dlp / gallery-dl | Bundled, latest at every build | Bundled, latest at every release build |
| YouTube JS challenges | Apple JavaScriptCore | Android's JavaScript sandbox (the WebView's V8), `JsEngine.kt` |
| Merging video + audio | AVFoundation | Android's `MediaMuxer` (`MediaMerger.kt`), MP4 or WebM, no re-encoding |
| Saving | Straight to Photos, share sheet as fallback | Straight to the gallery (`Pictures/UniDown`, `Movies/UniDown`), share sheet as fallback |

Differences:

- No conversion of video codecs: the iPad converts codecs that Photos can't take, but the Android gallery plays them all.
- Links can also be sent to UniDown from any app's **Share** menu. `unidown://open?url=<link>` works as on the iPad.

Fixes to the extractors in `Web-App/app/` or to `unidown_bridge.py` reach this app at the next build.

## Building

It needs JDK 17 or 21, the Android SDK (platform 35) and any Python 3 on the PC. `local.properties` says where the SDK is.

```
gradlew assembleRelease
```

The build:

1. copies the extractors and the bridge into `app/build/python-engine`;
2. downloads the latest pure-Python packages for Python 3.13 into `app/build/python-packages` (`scripts/fetch_packages.py`). The PC's own Python only downloads and unpacks them; nothing is installed. This runs on every release build, and on debug builds when the folder is missing. Pass `-PhostPython=<path>` to use another Python;
3. builds `app/build/outputs/apk/release/app-release.apk`, signed with the debug key so it installs by sideloading.

Copies of the APK go in `Android-Install/` (not in git). The APK is for 64-bit phones (arm64) and the emulator (x86_64).

`gradlew testDebugUnitTest` runs the same link, format, decoding and app-state tests as the iPad app. To check the Python engine on a device or emulator:

```
adb shell am start -n com.r914studio.unidown/.MainActivity --ez selftest true
adb logcat -s UNIDOWN
```
