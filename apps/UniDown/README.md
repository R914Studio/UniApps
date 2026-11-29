# UNIDOWN

Download videos and images from **public webpages, direct media links, TikTok, Instagram, Facebook, X (Twitter), Snapchat, YouTube and Pinterest**. No login needed.
Paste a link and UNIDOWN checks it right away, then shows the videos and/or images it found. You can pick a quality, download single items, or grab everything as a ZIP.

## Versions

Each version of the app lives in its own folder:

| Folder | Version | Runs on |
|---|---|---|
| [`Web-App/`](Web-App/README.md) | Web version: Python server + web page | Windows, macOS, Linux (open it in any browser) |
| [`iPad-App/`](iPad-App/README.md) | Native iPad app (Swift) | iPad, without the PC |
| [`iPhone-App/`](iPhone-App/README.md) | Native iPhone app (Swift, portrait only) | iPhone, without the PC |
| [`Android-Tablet-App/`](Android-Tablet-App/README.md) | Native Android tablet app (Kotlin, Jetpack Compose) | Android tablets (Android 8 and later, 64-bit), without the PC |
| [`Android-Phone-App/`](Android-Phone-App/README.md) | Native Android phone app (Kotlin, Jetpack Compose), laid out like the iPhone app | Android phones (Android 8 and later, 64-bit), without the PC |
| [`Windows-App/`](Windows-App/README.md) | Native Windows app (Rust) | Windows, without a server or browser |

The iPad, iPhone and Android apps use the same extraction code as the web version (`Web-App/app/extractors.py` and `Web-App/app/web_media.py`), copied in at build time.

## Start the web version

**Windows:** double-click `Web-App/run.bat`
**macOS / Linux:** `./Web-App/run.sh`

Then open <http://localhost:8001>. See [`Web-App/README.md`](Web-App/README.md) for details, the API and limitations.

## Other folders

- `docs/`: build notes

The iPad and iPhone apps are built by `.github/workflows/unidown-ipad.yml` and `unidown-iphone.yml` at the top of UniApps.
