# UNIDOWN for iPad (native app)

This folder contains the **native iPad version** of UNIDOWN, written in Swift/SwiftUI. The web version lives in [`../Web-App`](../Web-App/README.md). Nothing in this folder affects it.

The iPad app works on its own: it doesn't need the PC server or Tailscale.

## How it works

| Part | Web version | iPad version |
|---|---|---|
| UI | `Web-App/static/` HTML/CSS/JS | SwiftUI (`UniDown/Views`), same layout and colours |
| Extraction | `Web-App/app/extractors.py`, `Web-App/app/web_media.py` | **The same files.** They're copied into the app at build time and run in an embedded Python 3.14 |
| Server API | `Web-App/app/main.py` (FastAPI) | `python/unidown_bridge.py`, called from Swift through `UniDown/Data/PythonBridge.c` |
| yt-dlp / gallery-dl | pip, updated on start | Bundled. The latest versions are installed at every build |
| YouTube JS challenges | Node.js | Apple JavaScriptCore |
| Merging video + audio, iOS conversion | ffmpeg | AVFoundation (`UniDown/Data/MediaMerger.swift`) |
| Saving | Share sheet → Save to Photos | Saves straight to Photos, with the share sheet as a fallback |

Fixes to the extractors in `app/` reach both versions. To pick them up on the iPad, push and re-sideload the new build.

## Folder layout

```
iPad-App/
  project.yml            XcodeGen project (no .xcodeproj is committed)
  UniDown/App            app entry, AppModel (state), Theme
  UniDown/Data           Python bridge, engine, merging, Photos saving, demo/smoke modes
  UniDown/Views          screens and components
  UniDown/Resources      Inter + Space Grotesk fonts (OFL)
  UniDownTests           XCTests (they also start the real embedded Python)
  python/                unidown_bridge.py + iOS package list
  scripts/               fetch_python, install_python (build phase), screenshots, smoke, make_icon
```

The workflow file is in `.github/workflows/ipad.yml`, because GitHub only reads workflows from that folder.

## Building (no Mac needed)

Every push to `main` runs **iPad app** on GitHub Actions (macOS runner, about 15–20 minutes). The run:

1. downloads the iOS Python runtime and the latest yt-dlp / gallery-dl;
2. builds an unsigned `UniDown.ipa`;
3. runs the unit tests in an iPad simulator;
4. takes screenshots;
5. runs a live smoke test against real links.

Download the IPA with:

```
gh run download --name UniDown-ipa --dir iPad-App/iPad-Install
```

## Installing on the iPad

1. Connect the iPad to the PC and open **Sideloadly**.
2. Drag `iPad-Install/UniDown.ipa` in, enter your Apple ID and press Start.
3. On the iPad, go to **Settings › General › VPN & Device Management**, and trust your Apple ID.
4. Free Apple ID installs expire after **7 days**. Re-sideload the same IPA to renew.

## Using it

- Paste a link (or tap **Paste**). Like the web app, a pasted link is checked straight away.
- Tap **Save video / Save image**, or use the bulk buttons. Files go straight into Photos. The first time, iPadOS asks for permission to add photos.
- Deep link: `unidown://open?url=<link>` opens the app and checks the link.
