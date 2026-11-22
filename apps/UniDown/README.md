# UNIDOWN

Download videos and images from **public webpages, direct media links, TikTok, Instagram, Facebook, X (Twitter), Snapchat, YouTube and Pinterest**. No login needed.
Paste a link and UNIDOWN checks it right away, then shows the videos and/or images it found. You can pick a quality, download single items, or grab everything as a ZIP.

> **iPad and iPhone apps:** native Swift versions that work without the PC are in [`iPad-App/`](iPad-App/README.md) and [`iPhone-App/`](iPhone-App/README.md) (portrait only). Everything else in this README is about the web version.

## Run

**Windows:** double-click `run.bat`
**macOS / Linux:** `./run.sh`

Then open <http://localhost:8001>. On first run the script creates a virtual environment and installs the dependencies (Python 3.10+). Each later start also updates `yt-dlp` and `gallery-dl`, because the platforms change their sites often.

Manual start:

```bash
python -m venv .venv
.venv/Scripts/pip install -r requirements.txt     # .venv/bin/pip on macOS/Linux
.venv/Scripts/python -m uvicorn app.main:app --port 8001
```

## How it works

| Layer | Tech |
|---|---|
| Backend | FastAPI (Python) |
| Extraction | [yt-dlp](https://github.com/yt-dlp/yt-dlp), [gallery-dl](https://github.com/mikf/gallery-dl), the FxTwitter public API, Snapchat page data, OpenGraph tags |
| Video merging | ffmpeg (bundled via `imageio-ffmpeg`, no system install needed) |
| Frontend | Plain HTML/CSS/JS, no build step |

Each platform has an ordered list of extraction strategies in `app/extractors.py`. The first one that finds media wins. Downloads go through the server, so the right headers and filenames are applied. Downloads use opaque tokens for discovered media. Webpage scans and direct file requests reject local and private network destinations, including redirects.

### API

- `POST /api/analyze` `{ "url": "..." }` returns the post's title, author, and items (kind, preview URL, quality options)
- `GET /api/download/{token}/{index}?q={quality}` downloads one file
- `GET /api/zip/{token}?kind=all|video|image` downloads a ZIP bundle
- `GET /api/preview/{token}/{index}` returns a thumbnail proxy

## Limitations

- Only **public** content is supported. Webpage scanning reads the HTML (images, responsive/lazy image sources, video sources, media links, social preview tags and inline background images), up to 5 MB and 200 unique media URLs.
- Webpage scanning does not run JavaScript, crawl linked pages, or bypass logins, paywalls or DRM. CSS files and embedded third-party players are not scanned. Responsive image sizes with different URLs can appear separately. Local/LAN/Tailscale URLs cannot be scanned; you can still access UNIDOWN itself through Tailscale.
- **Instagram photo-only posts** usually need a login, so they fail with a clear message. Reels and video posts work.
- Platforms change often and sometimes rate-limit or region-block server IPs. If a platform stops working, update the extractors with `pip install -U yt-dlp gallery-dl`.
- Only download content you have the right to save.
