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

The app's logo and icons are drawn from the SVGs in `Windows-App/assets/logo/` by `Windows-App/assets/make_logo.py`, which also writes the iPad app's icon and logo.

## iPad app

The Xcode project is described in `iPad-App/project.yml` (XcodeGen) and built on a cloud Mac by `.github/workflows/ios.yml`, which runs the tests, takes screenshots and packages an unsigned `UNITV.ipa`. Install it with Sideloadly; downloaded IPAs go in `iPad-App/iPad-Install/` (not in git).

`iPad-App/Swift-Playgrounds-Test/` holds the first connection test made with Swift Playgrounds.

## Other folders

- `docs/`: how the iPad app is built and tested
- `ref/`: reference screenshots of the screen designs
- `.github/workflows/`: builds the iPad app
