"""UNIDOWN web server."""

from __future__ import annotations

import logging
import os
import re
import secrets
import shutil
import subprocess
import tempfile
import threading
import time
import zipfile
from pathlib import Path
from urllib.parse import quote

import httpx
from fastapi import FastAPI, HTTPException, Query
from fastapi.responses import FileResponse, StreamingResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel
from starlette.background import BackgroundTask
from starlette.concurrency import run_in_threadpool

from .extractors import ExtractionError, Media, Quality, Result, compat_selector, extract, ytdlp_options
from .extractors import detect_platform, normalize_url
from .web_media import check_request, extract_web, public_url

logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(name)s: %(message)s")
log = logging.getLogger("unidown")

ROOT = Path(__file__).resolve().parent.parent
STATIC = ROOT / "static"
CACHE_TTL = 60 * 30  # extracted links are kept for 30 minutes
CACHE_MAX = 500

app = FastAPI(title="UNIDOWN", docs_url=None, redoc_url=None)


@app.middleware("http")
async def revalidate_static(request, call_next):
    """Make Safari (incl. home-screen icons) check for a new page/script on every load,
    so updates show up without clearing the cache. Unchanged files just get a 304."""
    response = await call_next(request)
    if not request.url.path.startswith("/api/"):
        response.headers["Cache-Control"] = "no-cache"
    return response

# --------------------------------------------------------------------------- #
# Result cache: the browser only ever receives opaque tokens, so the server
# only downloads media discovered during analysis, rather than arbitrary URLs.
# --------------------------------------------------------------------------- #
_cache: dict[str, tuple[float, Result]] = {}
_lock = threading.Lock()


def _put(result: Result) -> str:
    token = secrets.token_urlsafe(12)
    now = time.time()
    with _lock:
        for k in [k for k, (t, _) in _cache.items() if now - t > CACHE_TTL]:
            del _cache[k]
        while len(_cache) >= CACHE_MAX:
            del _cache[next(iter(_cache))]
        _cache[token] = (now, result)
    return token


def _get(token: str) -> Result:
    with _lock:
        entry = _cache.get(token)
    if not entry or time.time() - entry[0] > CACHE_TTL:
        raise HTTPException(410, "This link has expired. Please analyze the URL again.")
    return entry[1]


def _media(result: Result, index: int) -> Media:
    if not 0 <= index < len(result.media):
        raise HTTPException(404, "Media not found")
    return result.media[index]


def _filename(result: Result, index: int, ext: str) -> str:
    safe_id = re.sub(r"[^A-Za-z0-9_-]", "", result.id)[:40] or "media"
    suffix = f"_{index + 1}" if len(result.media) > 1 else ""
    return f"UNIDOWN_{result.platform}_{safe_id}{suffix}.{ext}"


def _disposition(name: str) -> str:
    return f"attachment; filename=\"{name}\"; filename*=UTF-8''{quote(name)}"


# --------------------------------------------------------------------------- #
# API
# --------------------------------------------------------------------------- #
class AnalyzeIn(BaseModel):
    url: str


@app.post("/api/analyze")
async def analyze(body: AnalyzeIn):
    if not body.url.strip() or len(body.url) > 2048:
        raise HTTPException(400, "Please paste a valid link.")
    try:
        # Keep social URLs on their existing extractor; only new URLs use the page scanner.
        extractor = extract if detect_platform(normalize_url(body.url)) else extract_web
        result = await run_in_threadpool(extractor, normalize_url(body.url) if extractor is extract_web else body.url)
    except ExtractionError as exc:
        raise HTTPException(422, str(exc)) from exc
    except Exception as exc:  # noqa: BLE001
        log.exception("Unexpected extraction error")
        raise HTTPException(500, "Something went wrong while reading that link.") from exc

    token = _put(result)
    return {
        "token": token,
        "platform": result.platform,
        "title": result.title,
        "author": result.author,
        "items": [
            {
                "index": i,
                "kind": m.kind,
                "preview": f"/api/preview/{token}/{i}" if m.thumbnail else None,
                "width": m.width,
                "height": m.height,
                "duration": m.duration,
                "qualities": [{"id": qi, "label": q.label} for qi, q in enumerate(m.qualities)],
            }
            for i, m in enumerate(result.media)
        ],
    }


async def _proxy(url: str, headers: dict, filename: str | None = None, inline_type: str | None = None,
                 web: bool = False):
    async def check(request):
        await run_in_threadpool(public_url, str(request.url))

    client = httpx.AsyncClient(follow_redirects=True, timeout=httpx.Timeout(30, read=120),
                               event_hooks={"request": [check]} if web else {})
    req = client.build_request("GET", url, headers=headers)
    if web:
        try:
            upstream = await client.send(req, stream=True)
        except (ExtractionError, httpx.HTTPError) as exc:
            await client.aclose()
            raise HTTPException(502, "Couldn't fetch this media from a public URL. Try analyzing again.") from exc
    else:
        upstream = await client.send(req, stream=True)
    if upstream.status_code >= 400:
        await upstream.aclose()
        await client.aclose()
        raise HTTPException(502, "The platform refused to serve this file. Try analyzing again.")

    out_headers = {"Cache-Control": "private, max-age=600"}
    if web:
        out_headers.update({"X-Content-Type-Options": "nosniff", "Content-Security-Policy": "sandbox"})
    if upstream.headers.get("content-length"):
        out_headers["Content-Length"] = upstream.headers["content-length"]
    if filename:
        out_headers["Content-Disposition"] = _disposition(filename)

    async def close():
        await upstream.aclose()
        await client.aclose()

    return StreamingResponse(
        upstream.aiter_raw(),
        media_type=inline_type or upstream.headers.get("content-type", "application/octet-stream"),
        headers=out_headers,
        background=BackgroundTask(close),
    )


@app.get("/api/preview/{token}/{index}")
async def preview(token: str, index: int):
    result = _get(token)
    media = _media(result, index)
    if not media.thumbnail:
        raise HTTPException(404, "No preview")
    return await _proxy(media.thumbnail, media.thumb_headers, web=result.platform == "web")


def _ytdlp_download(media: Media, quality: Quality, workdir: str, web: bool = False) -> Path:
    import yt_dlp

    opts = ytdlp_options(
        {
            "skip_download": False,
            "ignore_no_formats_error": False,
            "format": quality.selector or compat_selector(),
            "format_sort": ["res", "vcodec:h264", "acodec:aac", "ext:mp4:m4a"],
            "merge_output_format": "mp4",
            "outtmpl": os.path.join(workdir, "%(id)s.%(ext)s"),
            "noplaylist": media.playlist_index is None,
            "retries": 3,
        }
    )
    if web:
        opts["http_headers"] = quality.headers
    if "ffmpeg_location" not in opts:
        opts["format"] = "b"  # no ffmpeg: progressive formats only
    if media.playlist_index is not None:
        opts["playlist_items"] = str(media.playlist_index)
    with yt_dlp.YoutubeDL(opts) as ydl:
        ydl.download([media.page_url])
    files = [p for p in Path(workdir).iterdir() if p.is_file() and not p.name.endswith((".part", ".ytdl"))]
    if not files:
        raise RuntimeError("yt-dlp produced no file")
    path = max(files, key=lambda p: p.stat().st_size)
    ff = opts.get("ffmpeg_location")
    return _make_ios_compatible(path, ff) if ff else path


def _probe(path: Path, ff: str) -> tuple[str | None, str | None, str | None]:
    """Return (video codec, video tag, audio codec) using ffmpeg's stream info."""
    out = subprocess.run([ff, "-hide_banner", "-i", str(path)], capture_output=True, text=True,
                         encoding="utf-8", errors="replace").stderr
    v = re.search(r"Video: (\w+)[^,(]*(?:\([^)]*\) )?(?:\((\w+) /)?", out)
    a = re.search(r"Audio: (\w+)", out)
    return (v.group(1) if v else None, v.group(2) if v else None, a.group(1) if a else None)


def _make_ios_compatible(path: Path, ff: str) -> Path:
    """Ensure H.264/H.265 (hvc1) + AAC in MP4 so iOS Photos accepts the video."""
    vcodec, vtag, acodec = _probe(path, ff)
    if vcodec is None:
        return path
    video_ok = vcodec in ("h264", "hevc")
    audio_ok = acodec in (None, "aac")
    hevc_tag_ok = vcodec != "hevc" or vtag == "hvc1"
    if video_ok and audio_ok and hevc_tag_ok and path.suffix == ".mp4":
        return path

    log.info("Converting %s for iOS (video=%s/%s audio=%s)", path.name, vcodec, vtag, acodec)
    out = path.with_name(path.stem + "_ios.mp4")
    cmd = [ff, "-hide_banner", "-loglevel", "error", "-y", "-i", str(path), "-map", "0:v:0", "-map", "0:a:0?"]
    if video_ok:
        cmd += ["-c:v", "copy"] + (["-tag:v", "hvc1"] if vcodec == "hevc" else [])
    else:
        cmd += ["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p"]
    cmd += ["-c:a", "copy"] if acodec == "aac" else ["-c:a", "aac", "-b:a", "160k"]
    cmd += ["-movflags", "+faststart", str(out)]
    result = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if result.returncode != 0 or not out.exists():
        log.warning("iOS conversion failed, sending original: %s", result.stderr[-400:])
        return path
    path.unlink(missing_ok=True)
    final = path.with_suffix(".mp4")
    out.replace(final)
    return final


@app.get("/api/download/{token}/{index}")
async def download(token: str, index: int, q: int = Query(0, ge=0)):
    result = _get(token)
    media = _media(result, index)
    quality = media.qualities[min(q, len(media.qualities) - 1)]

    if quality.mode == "direct":
        return await _proxy(quality.url, quality.headers, _filename(result, index, quality.ext), web=result.platform == "web")

    workdir = tempfile.mkdtemp(prefix="unidown_")
    try:
        path = await run_in_threadpool(_ytdlp_download, media, quality, workdir, result.platform == "web")
    except Exception as exc:  # noqa: BLE001
        shutil.rmtree(workdir, ignore_errors=True)
        log.warning("yt-dlp download failed: %s", exc)
        raise HTTPException(502, "Download failed. The platform may be rate-limiting; try again shortly.") from exc
    return FileResponse(
        path,
        filename=_filename(result, index, path.suffix.lstrip(".") or "mp4"),
        media_type="video/mp4" if path.suffix == ".mp4" else "application/octet-stream",
        background=BackgroundTask(shutil.rmtree, workdir, ignore_errors=True),
    )


def _build_zip(result: Result, kind: str, workdir: str) -> Path:
    zpath = Path(workdir) / "bundle.zip"
    added = 0
    with zipfile.ZipFile(zpath, "w", zipfile.ZIP_STORED) as zf, httpx.Client(
        follow_redirects=True, timeout=60,
        event_hooks={"request": [check_request]} if result.platform == "web" else {}
    ) as c:
        for i, media in enumerate(result.media):
            if kind != "all" and media.kind != kind:
                continue
            quality = media.qualities[0]
            try:
                if quality.mode == "direct":
                    target = Path(workdir) / f"item_{i}"
                    with c.stream("GET", quality.url, headers=quality.headers) as r:
                        r.raise_for_status()
                        with open(target, "wb") as fh:
                            for chunk in r.iter_bytes(1 << 16):
                                fh.write(chunk)
                    zf.write(target, _filename(result, i, quality.ext))
                    target.unlink(missing_ok=True)
                else:
                    sub = tempfile.mkdtemp(dir=workdir)
                    path = _ytdlp_download(media, quality, sub, result.platform == "web")
                    zf.write(path, _filename(result, i, path.suffix.lstrip(".") or "mp4"))
                    shutil.rmtree(sub, ignore_errors=True)
                added += 1
            except Exception as exc:  # noqa: BLE001
                log.warning("zip item %d failed: %s", i, exc)
    if not added:
        raise RuntimeError("nothing could be downloaded")
    return zpath


@app.get("/api/zip/{token}")
async def download_zip(token: str, kind: str = Query("all", pattern="^(all|video|image)$")):
    result = _get(token)
    workdir = tempfile.mkdtemp(prefix="unidown_zip_")
    try:
        path = await run_in_threadpool(_build_zip, result, kind, workdir)
    except Exception as exc:  # noqa: BLE001
        shutil.rmtree(workdir, ignore_errors=True)
        raise HTTPException(502, "Couldn't build the ZIP. Try downloading items individually.") from exc
    label = {"all": "all", "video": "videos", "image": "images"}[kind]
    safe_id = re.sub(r"[^A-Za-z0-9_-]", "", result.id)[:40] or "media"
    return FileResponse(
        path,
        filename=f"UNIDOWN_{result.platform}_{safe_id}_{label}.zip",
        media_type="application/zip",
        background=BackgroundTask(shutil.rmtree, workdir, ignore_errors=True),
    )


@app.get("/api/health")
async def health():
    return {"ok": True}


app.mount("/", StaticFiles(directory=STATIC, html=True), name="static")
