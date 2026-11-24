# UniTV

An IPTV player for Xtream Codes providers: live channels with a programme guide, movies, series, favourites and Quick Access.

## Versions

Each version of the app lives in its own folder:

| Folder | Version | Runs on |
|---|---|---|
| [`Windows-App/`](Windows-App/) | Native Windows app (Rust, egui) | Windows |
| [`iPad-App/`](iPad-App/) | Native iPad app (Swift, SwiftUI) | iPad |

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

## Other folders

- `docs/`: how the iPad app is built and tested
- `ref/`: reference screenshots of the screen designs
