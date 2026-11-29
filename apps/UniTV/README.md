# UniTV

An IPTV player for Xtream Codes providers: live channels with a programme guide, movies, series, favourites and Quick Access.

## Versions

Each version of the app lives in its own folder:

| Folder | Version | Runs on |
|---|---|---|
| [`Windows-App/`](Windows-App/) | Native Windows app (Rust, egui) | Windows |
| [`iPad-App/`](iPad-App/) | Native iPad app (Swift, SwiftUI) | iPad |
| [`iPhone-App/`](iPhone-App/) | Native iPhone app (Swift, SwiftUI), laid out upright | iPhone |
| [`Android-Tablet-App/`](Android-Tablet-App/) | Native Android tablet app (Kotlin, Jetpack Compose) | Android tablets (Android 8 and later) |
| [`Android-Phone-App/`](Android-Phone-App/) | Native Android phone app (Kotlin, Jetpack Compose), laid out upright | Android phones (Android 8 and later) |

## Windows app

```
cd Windows-App
cargo run --release
```

The finished program is `Windows-App\target\release\unitv.exe`.

UniTV plays video with **mpv**. It looks for `mpv.exe` next to `unitv.exe`, in an `mpv` folder beside it, or in the usual install places.

### Installer

```
cd Windows-App
powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
```

This builds the app, draws the wizard artwork, downloads the latest mpv (official Windows build) and compiles `installer\Output\UniTV-Setup-<version>.exe` (about 40 MB) with Inno Setup 6. It needs Python with Pillow, 7-Zip and Inno Setup 6. The version comes from `Windows-App/Cargo.toml`.

The installer:

- asks whether to install for **all users** (Program Files, needs admin) or **just me** (no admin);
- includes mpv, so UniTV plays video straight away;
- adds a **Start Menu** shortcut, and a **desktop** shortcut if that box is ticked;
- on uninstall, asks whether to also remove the settings (IPTV login, favourites, Quick Access, watch history), with **No** as the default.

The app's logo and icons are drawn from the SVGs in `Windows-App/assets/logo/` by `Windows-App/assets/make_logo.py`, which also writes the iPad app's icon and logo.

## iPad app

The Xcode project is described in `iPad-App/project.yml` (XcodeGen) and built on a cloud Mac by `.github/workflows/unitv-ipad.yml` (at the top of UniApps), which runs the tests, takes screenshots and packages an unsigned `UNITV.ipa`. Install it with Sideloadly; downloaded IPAs go in `iPad-App/iPad-Install/` (not in git).

`iPad-App/Swift-Playgrounds-Test/` holds the first connection test made with Swift Playgrounds.

## iPhone app

The iPad app laid out for a phone held upright: the tabs along the bottom, the search under the logo, the player across the top of Quick Access with the channels under it, the Live preview over the channel list (its schedule in a sheet), three posters a row in Movies and Series, and each series on its own page. Full screen turns sideways and has all the controls; upright, the phone's own buttons set the volume.

The Xcode project is described in `iPhone-App/project.yml` and built on a cloud Mac by `.github/workflows/unitv-iphone.yml`, which runs the tests, takes portrait screenshots on an iPhone simulator and packages an unsigned `UNITV.ipa`. Its bundle id is `com.r914studio.unitv.iphone`. Downloaded IPAs go in `iPhone-App/iPhone-Install/` (not in git).

## Android app

The iPad app's twin for Android tablets: the same tabs, layout and behaviour, in Kotlin with Jetpack Compose, playing video with mpv (`dev.jdtech.mpv:libmpv`). Its settings and library use the same files and keys as the iPad and Windows apps.

```
cd Android-Tablet-App
gradlew assembleRelease
```

It needs JDK 17 or 21 and the Android SDK (platform 35); `local.properties` says where the SDK is. The APK is `app/build/outputs/apk/release/app-release.apk`, signed with the debug key so it installs by sideloading; copies go in `Android-Tablet-App/Android-Install/` (not in git). `gradlew testDebugUnitTest` runs the same data tests as the iPad app.

Picture settings differ from the other apps only where the hardware does: no AI upscaling (Apple's MetalFX on the iPad, NVIDIA RTX on Windows), no RTX HDR, and no deinterlacing (the Android build of mpv comes without FFmpeg's filters). Deband, sharper scaling, smooth motion, sharpness and the colour sliders run on the tablet's graphics chip, as on Windows.

## Other folders

- `docs/`: how the iPad app is built and tested
- `ref/`: reference screenshots of the screen designs

## Android phone app

The Android tablet app laid out for a phone held upright, the same way as the iPhone app. Its id is `com.r914studio.unitv.phone`, so it can sit beside the tablet version.

```
cd Android-Phone-App
gradlew assembleRelease
```

Copies of the APK go in `Android-Phone-App/Android-Install/` (not in git).
