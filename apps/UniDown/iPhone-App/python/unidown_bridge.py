"""Bridge between the native iPhone app (Swift) and UNIDOWN's Python extractors.

This plays the role of Web-App/app/main.py on the PC: it calls the very same
`app.extractors` / `app.web_media` code, keeps analyzed results behind opaque
tokens and downloads the chosen media. Swift calls the functions below through
the C bridge (PythonBridge.c). Every function takes one string and returns a
JSON string: {"ok": true, "data": ...} or {"ok": false, "error": "..."}.

Differences from the server, because iOS has no ffmpeg or subprocesses:
  * yt-dlp downloads the separate video and audio streams; Swift merges them
    with AVFoundation (and converts codecs Photos can't take).
  * YouTube's JavaScript challenges run in Apple's JavaScriptCore through the
    native `unidown_native.run_js` hook instead of Node/Deno.
"""

from __future__ import annotations

import json
import logging
import os
import secrets
import sys
import threading
import time
import traceback
from collections import deque


# --------------------------------------------------------------------------- #
# Environment: writable cache dirs and a CA bundle (iOS has no system bundle
# that OpenSSL can read).
# --------------------------------------------------------------------------- #
def _setup_env() -> None:
    home = os.path.expanduser("~")
    caches = os.path.join(home, "Library", "Caches")
    support = os.path.join(home, "Library", "Application Support")
    for d in (caches, support):
        try:
            os.makedirs(d, exist_ok=True)
        except OSError:
            pass
    os.environ.setdefault("XDG_CACHE_HOME", caches)
    os.environ.setdefault("XDG_CONFIG_HOME", support)
    try:
        import certifi

        os.environ["SSL_CERT_FILE"] = certifi.where()
        os.environ.setdefault("REQUESTS_CA_BUNDLE", certifi.where())
    except Exception:  # noqa: BLE001
        pass


_setup_env()

# Recent log lines, exposed for diagnostics (smoke test / debugging).
_log_lines: deque[str] = deque(maxlen=400)


class _RingHandler(logging.Handler):
    def emit(self, record):  # noqa: D401
        try:
            _log_lines.append(self.format(record))
        except Exception:  # noqa: BLE001
            pass


_handler = _RingHandler()
_handler.setFormatter(logging.Formatter("%(asctime)s %(levelname)s %(name)s: %(message)s"))
logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(name)s: %(message)s")
logging.getLogger().addHandler(_handler)
log = logging.getLogger("unidown")

from app import extractors  # noqa: E402  (shared with the PC server, copied at build time)
from app.extractors import (  # noqa: E402
    ExtractionError,
    Media,
    Quality,
    Result,
    compat_selector,
    detect_platform,
    extract,
    normalize_url,
)
from app.web_media import check_request, extract_web  # noqa: E402

# --------------------------------------------------------------------------- #
# yt-dlp on iOS: no external JS runtimes / ffmpeg to probe.
# --------------------------------------------------------------------------- #
_original_ytdlp_options = extractors.ytdlp_options


class _YtdlpLogger:
    """yt-dlp runs quiet; keep its warnings in the engine log for diagnostics."""

    _log = logging.getLogger("yt-dlp")

    def debug(self, msg):
        if msg.startswith("[jsc") or "challenge" in msg.lower():
            self._log.info(msg)

    def info(self, msg):
        self.debug(msg)

    def warning(self, msg):
        self._log.warning(msg)

    def error(self, msg):
        self._log.error(msg)


def _ytdlp_options(extra: dict | None = None) -> dict:
    opts = _original_ytdlp_options(extra)
    opts.setdefault("logger", _YtdlpLogger())
    opts["js_runtimes"] = {}  # don't try to spawn deno/node; JavaScriptCore is registered below
    opts.pop("ffmpeg_location", None)
    return opts


extractors.ytdlp_options = _ytdlp_options

JSC_AVAILABLE = False


def _register_javascriptcore() -> None:
    """Solve YouTube's signature / n challenges with JavaScriptCore."""
    global JSC_AVAILABLE
    try:
        import unidown_native  # provided by the app (PythonBridge.c)
        from yt_dlp.extractor.youtube.jsc._builtin.ejs import EJSBaseJCP
        from yt_dlp.extractor.youtube.jsc.provider import register_preference, register_provider
        from yt_dlp.extractor.youtube.pot._provider import BuiltinIEContentProvider
        from yt_dlp.utils._jsruntime import JsRuntimeInfo
    except Exception as exc:  # noqa: BLE001
        log.warning("JavaScriptCore challenge solver unavailable: %s", exc)
        return

    @register_provider
    class JavaScriptCoreJCP(EJSBaseJCP, BuiltinIEContentProvider):
        PROVIDER_NAME = "javascriptcore"
        JS_RUNTIME_NAME = "javascriptcore"

        @property
        def runtime_info(self):
            return JsRuntimeInfo(name="javascriptcore", path="builtin", version="1.0.0", version_tuple=(1, 0, 0))

        def _run_js_runtime(self, stdin: str, /) -> str:
            return unidown_native.run_js(stdin)

    @register_preference(JavaScriptCoreJCP)
    def _preference(provider, requests) -> int:
        return 1000

    JSC_AVAILABLE = True


_register_javascriptcore()


# --------------------------------------------------------------------------- #
# JSON helpers
# --------------------------------------------------------------------------- #
def _ok(data) -> str:
    return json.dumps({"ok": True, "data": data})


def _err(message: str) -> str:
    return json.dumps({"ok": False, "error": message})


def _args(arg: str) -> dict:
    try:
        value = json.loads(arg)
        return value if isinstance(value, dict) else {}
    except ValueError:
        return {}


def _str_headers(headers: dict | None) -> dict:
    return {str(k): str(v) for k, v in (headers or {}).items() if v is not None}


# --------------------------------------------------------------------------- #
# Result cache (same rules as the server)
# --------------------------------------------------------------------------- #
CACHE_TTL = 60 * 30
CACHE_MAX = 500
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


def _get(token: str) -> Result | None:
    with _lock:
        entry = _cache.get(token)
    if not entry or time.time() - entry[0] > CACHE_TTL:
        return None
    return entry[1]


def _filename(result: Result, index: int, ext: str) -> str:
    import re

    safe_id = re.sub(r"[^A-Za-z0-9_-]", "", result.id)[:40] or "media"
    suffix = f"_{index + 1}" if len(result.media) > 1 else ""
    return f"UniDown_{result.platform}_{safe_id}{suffix}.{ext}"


# --------------------------------------------------------------------------- #
# Analyze
# --------------------------------------------------------------------------- #
def _quality_options(m: Media) -> list[dict]:
    """The quality menu, highest resolution first and without the generic "Best".

    "Best" prefers Photos-friendly codecs over size, so it can pick less than
    the top resolution; an explicit height asks for exactly that size. Ids stay
    the server-side indexes, so start_download picks the same entry.
    """
    import re

    options = [{"id": qi, "label": q.label} for qi, q in enumerate(m.qualities)]
    if len(options) > 1 and options[0]["label"] == "Best":
        options = options[1:]
    for o in options:
        o["label"] = re.sub(r"^Best \((.+)\)$", r"\1", o["label"])
    return options


def analyze(arg: str) -> str:
    url = _args(arg).get("url") or ""
    if not isinstance(url, str) or not url.strip() or len(url) > 2048:
        return _err("Please paste a valid link.")
    try:
        # Keep social URLs on their existing extractor; only new URLs use the page scanner.
        extractor = extract if detect_platform(normalize_url(url)) else extract_web
        result = extractor(normalize_url(url) if extractor is extract_web else url)
    except ExtractionError as exc:
        return _err(str(exc))
    except Exception:  # noqa: BLE001
        log.exception("Unexpected extraction error")
        return _err("Something went wrong while reading that link.")

    token = _put(result)
    return _ok({
        "token": token,
        "platform": result.platform,
        "title": result.title,
        "author": result.author,
        "items": [
            {
                "index": i,
                "kind": m.kind,
                "preview": {"url": m.thumbnail, "headers": _str_headers(m.thumb_headers)} if m.thumbnail else None,
                "width": m.width,
                "height": m.height,
                "duration": m.duration,
                "qualities": _quality_options(m),
            }
            for i, m in enumerate(result.media)
        ],
    })


# --------------------------------------------------------------------------- #
# Image size: many sources don't report it, so read just the file's header.
# --------------------------------------------------------------------------- #
_PROBE_LIMIT = 512 * 1024  # JPEG EXIF thumbnails can push the size marker far in


def _parse_image_size(b: bytes) -> tuple[int, int] | None:
    """(width, height) from the start of a PNG, GIF, JPEG or WebP file."""
    import struct

    if b[:8] == b"\x89PNG\r\n\x1a\n" and len(b) >= 24:
        return struct.unpack(">II", b[16:24])
    if b[:6] in (b"GIF87a", b"GIF89a") and len(b) >= 10:
        return struct.unpack("<HH", b[6:10])
    if b[:4] == b"RIFF" and b[8:12] == b"WEBP" and len(b) >= 30:
        chunk = b[12:16]
        if chunk == b"VP8 " and b[23:26] == b"\x9d\x01\x2a":
            w, h = struct.unpack("<HH", b[26:30])
            return w & 0x3FFF, h & 0x3FFF
        if chunk == b"VP8L" and b[20] == 0x2F:
            bits = int.from_bytes(b[21:25], "little")
            return (bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1
        if chunk == b"VP8X":
            return int.from_bytes(b[24:27], "little") + 1, int.from_bytes(b[27:30], "little") + 1
        return None
    if b[:2] == b"\xff\xd8":
        i = 2
        while i + 9 < len(b):
            if b[i] != 0xFF:
                i += 1
                continue
            marker = b[i + 1]
            if marker in (0xD8, 0x01) or 0xD0 <= marker <= 0xD7 or marker == 0xFF:
                i += 1 if marker == 0xFF else 2
                continue
            seg = struct.unpack(">H", b[i + 2:i + 4])[0]
            # SOF0..SOF15 except DHT (C4), JPG (C8) and DAC (CC)
            if 0xC0 <= marker <= 0xCF and marker not in (0xC4, 0xC8, 0xCC):
                h, w = struct.unpack(">HH", b[i + 5:i + 9])
                return w, h
            i += 2 + seg
    return None


def image_size(arg: str) -> str:
    """{token, index} -> {width, height} of an image item (0 x 0 if unknown)."""
    import httpx

    a = _args(arg)
    result = _get(str(a.get("token") or ""))
    try:
        index = int(a.get("index", 0))
    except (TypeError, ValueError):
        index = -1
    if result is None or not 0 <= index < len(result.media):
        return _err("Media not found")
    media = result.media[index]
    if media.width and media.height:
        return _ok({"width": media.width, "height": media.height})
    quality = media.qualities[0]
    if media.kind != "image" or quality.mode != "direct" or not quality.url:
        return _ok({"width": 0, "height": 0})
    web = result.platform == "web"
    data = b""
    try:
        with httpx.Client(
            follow_redirects=True,
            timeout=httpx.Timeout(10),
            event_hooks={"request": [check_request]} if web else {},
        ) as client, client.stream("GET", quality.url, headers=quality.headers) as r:
            if r.status_code < 400:
                for chunk in r.iter_bytes(1 << 14):
                    data += chunk
                    size = _parse_image_size(data)
                    if size or len(data) >= _PROBE_LIMIT:
                        break
    except Exception as exc:  # noqa: BLE001
        log.info("Image size probe failed: %s", exc)
    size = _parse_image_size(data) if data else None
    if not size or size[0] <= 0 or size[1] <= 0:
        return _ok({"width": 0, "height": 0})
    media.width, media.height = size
    return _ok({"width": size[0], "height": size[1]})


# --------------------------------------------------------------------------- #
# Downloads (run on Python threads; Swift polls job_status)
# --------------------------------------------------------------------------- #
class _Job:
    def __init__(self):
        self.state = "running"  # running | done | error
        self.got = 0
        self.total = 0
        self.part = 1
        self.parts = 1
        self.files: list[dict] = []
        self.name = ""
        self.error = ""
        self.created = time.time()


_jobs: dict[str, _Job] = {}


class _Failed(Exception):
    """A download error with a user-facing message."""


def start_download(arg: str) -> str:
    a = _args(arg)
    result = _get(str(a.get("token") or ""))
    if result is None:
        return _err("This link has expired. Please analyze the URL again.")
    try:
        index, q = int(a.get("index", 0)), max(0, int(a.get("q", 0)))
    except (TypeError, ValueError):
        return _err("Media not found")
    if not 0 <= index < len(result.media):
        return _err("Media not found")
    workdir = str(a.get("dir") or "")
    if not workdir:
        return _err("No download folder")
    os.makedirs(workdir, exist_ok=True)

    media = result.media[index]
    quality = media.qualities[min(q, len(media.qualities) - 1)]
    job = _Job()
    job_id = secrets.token_hex(8)
    now = time.time()
    with _lock:
        for k in [k for k, j in _jobs.items() if now - j.created > 3600]:
            del _jobs[k]
        _jobs[job_id] = job
    threading.Thread(
        target=_run_job, args=(job, result, index, media, quality, workdir), daemon=True, name=f"dl-{job_id}"
    ).start()
    return _ok({"job": job_id})


def job_status(arg: str) -> str:
    with _lock:
        job = _jobs.get(arg.strip())
    if job is None:
        return _err("Download not found")
    return _ok({
        "state": job.state,
        "got": job.got,
        "total": job.total,
        "part": job.part,
        "parts": job.parts,
        "files": job.files,
        "name": job.name,
        "error": job.error,
    })


def _run_job(job: _Job, result: Result, index: int, media: Media, quality: Quality, workdir: str) -> None:
    web = result.platform == "web"
    try:
        if quality.mode == "direct":
            path = _download_direct(job, quality, workdir, web)
            job.files = [{"path": path, "role": "single", "kind": media.kind}]
            ext = quality.ext
        else:
            job.files = _download_ytdlp(job, media, quality, workdir, web)
            ext = "mp4" if len(job.files) > 1 else (job.files[0]["path"].rsplit(".", 1)[-1] or "mp4")
        job.name = _filename(result, index, ext)
        job.state = "done"
    except _Failed as exc:
        job.error, job.state = str(exc), "error"
    except Exception as exc:  # noqa: BLE001
        log.warning("Download failed: %s\n%s", exc, traceback.format_exc())
        job.error = (
            "Download failed. The platform may be rate-limiting; try again shortly."
            if quality.mode != "direct"
            else "The platform refused to serve this file. Try analyzing again."
        )
        job.state = "error"


def _download_direct(job: _Job, quality: Quality, workdir: str, web: bool) -> str:
    import httpx

    path = os.path.join(workdir, f"media.{quality.ext or 'bin'}")
    try:
        with httpx.Client(
            follow_redirects=True,
            timeout=httpx.Timeout(30, read=120),
            event_hooks={"request": [check_request]} if web else {},
        ) as client, client.stream("GET", quality.url, headers=quality.headers) as r:
            if r.status_code >= 400:
                raise _Failed("The platform refused to serve this file. Try analyzing again.")
            job.total = int(r.headers.get("content-length") or 0)
            with open(path, "wb") as fh:
                for chunk in r.iter_raw(1 << 16):
                    fh.write(chunk)
                    job.got += len(chunk)
    except (ExtractionError, httpx.HTTPError) as exc:
        if web:
            raise _Failed("Couldn't fetch this media from a public URL. Try analyzing again.") from exc
        raise
    return path


def _download_ytdlp(job: _Job, media: Media, quality: Quality, workdir: str, web: bool) -> list[dict]:
    import yt_dlp

    def hook(d):
        if d.get("status") in ("downloading", "finished"):
            job.got = int(d.get("downloaded_bytes") or 0)
            job.total = int(d.get("total_bytes") or d.get("total_bytes_estimate") or 0)

    opts = extractors.ytdlp_options({
        "skip_download": False,
        "ignore_no_formats_error": False,
        "format": quality.selector or compat_selector(),
        "format_sort": ["res", "vcodec:h264", "acodec:aac", "ext:mp4:m4a"],
        "noplaylist": media.playlist_index is None,
        "retries": 3,
        "progress_hooks": [hook],
    })
    if web:
        opts["http_headers"] = quality.headers
    if media.playlist_index is not None:
        opts["playlist_items"] = str(media.playlist_index)

    with yt_dlp.YoutubeDL(opts) as ydl:
        info = ydl.extract_info(media.page_url, download=False)
        if not info:
            raise RuntimeError("yt-dlp returned nothing")
        if info.get("entries") is not None:
            entries = [e for e in info["entries"] if e]
            if not entries:
                raise RuntimeError("playlist item not found")
            info = entries[0]
        formats = info.get("requested_formats") or [info]
        job.parts = len(formats)
        files = []
        for n, fmt in enumerate(formats, start=1):
            job.part, job.got, job.total = n, 0, 0
            has_video = (fmt.get("vcodec") or "none") != "none" or len(formats) == 1
            role = "single" if len(formats) == 1 else ("video" if has_video else "audio")
            ext = fmt.get("ext") or ("mp4" if has_video else "m4a")
            path = os.path.join(workdir, f"{role}.{ext}")
            new_info = dict(info)
            new_info.update(fmt)
            new_info.pop("requested_formats", None)
            new_info["ext"] = ext
            if not ydl.dl(path, new_info) or not os.path.exists(path):
                raise RuntimeError("yt-dlp produced no file")
            files.append({
                "path": path,
                "role": role,
                "kind": "video" if has_video else "audio",
                "vcodec": fmt.get("vcodec"),
                "acodec": fmt.get("acodec"),
                "protocol": fmt.get("protocol"),
            })
        return files


# --------------------------------------------------------------------------- #
# Diagnostics
# --------------------------------------------------------------------------- #
def selftest(arg: str = "") -> str:
    info = {"python": sys.version.split()[0], "platform": sys.platform, "jsc": JSC_AVAILABLE}
    for mod in ("yt_dlp", "gallery_dl", "httpx", "requests", "certifi", "yt_dlp_ejs", "ssl", "sqlite3"):
        try:
            m = __import__(mod)
            info[mod] = getattr(m, "__version__", None) or getattr(getattr(m, "version", None), "__version__", None) or "ok"
            if mod == "yt_dlp":
                from yt_dlp.version import __version__ as v

                info[mod] = v
            if mod == "ssl":
                info[mod] = m.OPENSSL_VERSION
        except Exception as exc:  # noqa: BLE001
            info[mod] = f"ERROR: {exc}"
    if JSC_AVAILABLE:
        try:
            import unidown_native

            info["js"] = unidown_native.run_js("console.log(JSON.stringify({sum: 20 + 22}))").strip()
        except Exception as exc:  # noqa: BLE001
            info["js"] = f"ERROR: {exc}"
    return _ok(info)


def logs(arg: str = "") -> str:
    return _ok(list(_log_lines))
