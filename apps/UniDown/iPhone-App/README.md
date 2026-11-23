# UNIDOWN for iPhone (native app, portrait only)

This folder contains the **native iPhone version** of UNIDOWN, written in Swift/SwiftUI. It is a copy of the iPad app in [`../iPad-App`](../iPad-App/README.md), with the layout rebuilt for a phone held upright:

- portrait only (no rotation), iPhone only;
- link box with a full-width **Check link** button under the text field;
- results in two columns, with compact cards (size, quality menu, **Save**);
- bulk buttons stacked full width under the title.

The web version lives in [`../Web-App`](../Web-App/README.md) and the iPad version in `iPad-App/`. Nothing in this folder affects either of them.

The app works on its own: it doesn't need the PC server or Tailscale. It uses the bundle ID `com.r914studio.unidown.iphone`, so it doesn't clash with the iPad app.

## How it works

Same engine as the iPad app:

| Part | How |
|---|---|
| UI | SwiftUI (`UniDown/Views`), same colours and fonts as the web app |
| Extraction | The web app's `Web-App/app/extractors.py` and `Web-App/app/web_media.py`, copied in at build time and run in an embedded Python 3.14 |
| Bridge | `python/unidown_bridge.py`, called from Swift through `UniDown/Data/PythonBridge.c` |
| YouTube JS challenges | Apple JavaScriptCore |
| Merging video + audio | AVFoundation (`UniDown/Data/MediaMerger.swift`) |
| Saving | Straight to Photos, with the share sheet as a fallback |

Videos list real resolutions, highest first and pre-selected. Images show their pixel size (read from the file when the site doesn't report it).

## Building (no Mac needed)

Pushing changes under `iPhone-App/` (or `app/`) to `main` runs **iPhone app** on GitHub Actions (`.github/workflows/iphone.yml`). The run builds an unsigned IPA, runs the tests in an iPhone simulator, takes portrait screenshots and runs a live smoke test.

Download the IPA with:

```
gh run download --name UniDown-iPhone-ipa --dir iPhone-App/iPhone-Install
```

## Installing on the iPhone

1. Connect the iPhone to the PC and open **Sideloadly**.
2. Drag `iPhone-Install/UniDown.ipa` in, enter your Apple ID and press Start.
3. If the iPhone asks, turn on **Settings › Privacy & Security › Developer Mode** and restart.
4. Go to **Settings › General › VPN & Device Management** and trust your Apple ID.
5. Free Apple ID installs expire after **7 days**. Re-sideload the same IPA to renew.
