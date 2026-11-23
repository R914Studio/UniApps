# UniDown for Windows

The **native Windows version** of UniDown, written in Rust. It does what the web version in [`../Web-App`](../Web-App/README.md) does, without a server or a browser: paste a link, see the videos and images it holds, pick a quality, and save them.

## Run

Build and start it:

```
cargo run --release
```

The finished program is `target\release\unidown.exe`; you can copy it anywhere.

On the **first start** UniDown downloads its three helper programs (about 150 MB) into `%LOCALAPPDATA%\UniDown\tools`. After that, it checks for updates to yt-dlp and gallery-dl once a day, because the platforms change their sites often.

Downloads go to `Downloads\UniDown`. Use **Change…** at the bottom of the window to pick another folder; the choice is kept in `%APPDATA%\UniDown\config.json`.

## Installer

```
powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
```

This builds the app, draws the artwork, downloads the latest yt-dlp, gallery-dl and ffmpeg, and compiles `installer\Output\UniDown-Setup-<version>.exe` with Inno Setup 6 (about 60 MB).

The installer:

- asks whether to install for **all users** (Program Files, needs admin) or **just me** (no admin);
- adds a **Start Menu** shortcut, and a **desktop** shortcut if that box is ticked;
- includes the helper programs, so UniDown works straight away, even offline. On first start UniDown copies them to `%LOCALAPPDATA%\UniDown\tools`, where it keeps them up to date;
- on uninstall removes the app, those helper copies and the settings. Downloaded videos and images are kept.

The version comes from `Cargo.toml`.

## How it works

| Part | Language | Notes |
|---|---|---|
| Window, screens, buttons | Rust (egui) | UniApps design language: dark green and gold, like UniView |
| X (Twitter), Snapchat, Facebook posts, OpenGraph | Rust | Ported from `../Web-App/app/extractors.py` |
| Ordinary web pages (images, videos, links) | Rust | Ported from `../Web-App/app/web_media.py` |
| Downloading files, previews, settings | Rust | |
| YouTube, TikTok, Instagram, Facebook videos | yt-dlp (Python, bundled exe) | No Rust equivalent keeps up with these sites |
| Image posts, carousels, Pinterest | gallery-dl (Python, bundled exe) | Same reason |
| Joining video and audio | ffmpeg | From the `imageio-ffmpeg` package, like the web version |

The helper programs come from their official releases:

- yt-dlp: `github.com/yt-dlp/yt-dlp` releases
- gallery-dl: `github.com/gdl-org/builds` releases (gallery-dl's official Windows builds)
- ffmpeg: the `imageio-ffmpeg` package on PyPI

Each platform has the same ordered list of strategies as the web version (`src/extract/mod.rs`); the first that finds media wins.

### Differences from the web version

- **Download all** saves every file into the download folder instead of making a ZIP.
- Videos aren't converted for iPhone Photos (Windows plays them as they are). The format choice still prefers H.264 + AAC, which plays everywhere.
- Local and private network addresses can be scanned: the web version blocks them to protect the server, which a desktop app doesn't need.

## Files

```
src/
  main.rs          window and screens
  theme.rs         colors and buttons (UniApps design language)
  text.rs          fonts and Arabic text support
  extract/         link checking, one file per strategy
  download.rs      saving files, progress
  thumbs.rs        preview pictures
  tools.rs         setting up / updating yt-dlp, gallery-dl, ffmpeg
  config.rs        settings
assets/
  make_assets.py   draws logo.png, icon.png and unidown.ico
```

## Tests

```
cargo test                          # offline tests
cargo test -- --ignored --nocapture # live tests against real sites
```
