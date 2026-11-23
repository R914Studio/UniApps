"""Discover publicly accessible media in ordinary HTML pages."""
from __future__ import annotations

import hashlib
import ipaddress
import re
import socket
from html.parser import HTMLParser
from urllib.parse import urljoin, urlparse

import httpx

from .extractors import BROWSER_UA, ExtractionError, Media, Quality, Result

IMAGES = {"jpg", "jpeg", "png", "gif", "webp", "avif", "heic", "bmp", "svg", "tif", "tiff"}
VIDEOS = {"mp4", "webm", "mov", "m4v", "mkv", "ogv", "avi"}
MAX_ITEMS = 200
MAX_HTML = 5 * 1024 * 1024


def public_url(url: str) -> None:
    """Reject local/LAN/Tailscale destinations, including redirect targets."""
    try:
        parsed = urlparse(url)
        if parsed.scheme not in ("http", "https") or not parsed.hostname or parsed.username or parsed.password:
            raise ValueError("invalid URL")
        addresses = socket.getaddrinfo(parsed.hostname, parsed.port or (443 if parsed.scheme == "https" else 80), type=socket.SOCK_STREAM)
        if not addresses or any(not ipaddress.ip_address(a[4][0]).is_global for a in addresses):
            raise ValueError("private destination")
    except (ValueError, OSError) as exc:
        raise ExtractionError("Use a public HTTP or HTTPS URL. Local and private network addresses are unavailable.") from exc


def check_request(request: httpx.Request) -> None:
    public_url(str(request.url))


def extension(url: str) -> str:
    return urlparse(url).path.rsplit(".", 1)[-1].lower()


class PageMedia(HTMLParser):
    def __init__(self, url: str):
        super().__init__(convert_charrefs=True)
        self.base = url
        self.candidates: list[tuple[str, str, str | None, int | None, int | None]] = []
        self.title = ""
        self.in_title = False
        self.in_video = False
        self.poster = None
        self.has_base = False

    def add(self, raw, kind, poster=None, width=None, height=None):
        if raw and len(self.candidates) < MAX_ITEMS * 5:
            url = urljoin(self.base, raw.strip()).split("#", 1)[0]
            if urlparse(url).scheme in ("http", "https"):
                self.candidates.append((url, kind, urljoin(self.base, poster) if poster else None, width, height))

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "base" and a.get("href") and not self.has_base:
            self.base = urljoin(self.base, a["href"])
            self.has_base = True
        if tag == "title":
            self.in_title = True
        if tag == "video":
            self.in_video, self.poster = True, a.get("poster")
            self.add(a.get("src"), "video", self.poster)
        if tag == "source" and self.in_video:
            self.add(a.get("src"), "video", self.poster)
        if tag in ("img", "source") and not self.in_video:
            def dimension(key):
                return int(a[key]) if (a.get(key) or "").isdigit() else None
            for key in ("src", "data-src", "data-original", "data-lazy-src"):
                self.add(a.get(key), "image", width=dimension("width"), height=dimension("height"))
            for key in ("srcset", "data-srcset"):
                # Keep the largest responsive alternative rather than every size.
                variants = []
                for entry in (a.get(key) or "").split(","):
                    parts = entry.strip().split()
                    if parts:
                        score = re.match(r"[\d.]+", parts[-1]) if len(parts) > 1 else None
                        variants.append((float(score[0]) if score else 0, parts[0]))
                if variants:
                    self.add(max(variants, key=lambda v: v[0])[1], "image")
        if tag == "meta":
            key = (a.get("property") or a.get("name") or "").lower()
            if key in ("og:image", "og:image:url", "og:image:secure_url", "twitter:image", "twitter:image:src"):
                self.add(a.get("content"), "image")
            if key in ("og:video", "og:video:url", "og:video:secure_url", "twitter:player:stream"):
                raw = a.get("content") or ""
                # og:video can also point at a player HTML page.
                if extension(raw) in VIDEOS | {"m3u8", "mpd"}:
                    self.add(raw, "video")
        if tag == "a" and a.get("href"):
            ext = extension(a["href"])
            if ext in IMAGES | VIDEOS | {"m3u8", "mpd"}:
                self.add(a["href"], "image" if ext in IMAGES else "video")
        for raw in re.findall(r"url\(\s*['\"]?([^)'\"]+)", a.get("style") or "", re.I):
            self.add(raw, "image")

    def handle_endtag(self, tag):
        if tag == "title":
            self.in_title = False
        if tag == "video":
            self.in_video, self.poster = False, None

    def handle_data(self, data):
        if self.in_title:
            self.title += data


def extract_web(url: str) -> Result:
    try:
        with httpx.Client(headers={"User-Agent": BROWSER_UA}, follow_redirects=True,
                          max_redirects=8, timeout=20, event_hooks={"request": [check_request]}) as client:
            with client.stream("GET", url) as response:
                response.raise_for_status()
                final = str(response.url)
                content_type = response.headers.get("content-type", "").split(";", 1)[0].lower()
                parser = PageMedia(final)
                if content_type.startswith(("image/", "video/")):
                    parser.add(final, "image" if content_type.startswith("image/") else "video")
                elif extension(final) in {"m3u8", "mpd"}:
                    parser.add(final, "video")
                elif content_type in ("text/html", "application/xhtml+xml", ""):
                    body = bytearray()
                    for chunk in response.iter_bytes():
                        body.extend(chunk)
                        if len(body) > MAX_HTML:
                            raise ExtractionError("This page is too large to scan (5 MB limit).")
                    parser.feed(body.decode(response.encoding or "utf-8", errors="replace"))
                else:
                    raise ExtractionError("That URL does not contain a webpage, image or video.")
    except httpx.HTTPError as exc:
        raise ExtractionError("Couldn't read that page. It may be unavailable, blocked or require a login.") from exc

    headers = {"User-Agent": BROWSER_UA, "Referer": final}
    media, seen, hosts = [], set(), {}
    for source, kind, poster, width, height in parser.candidates:
        if source in seen:
            continue
        seen.add(source)
        # Resolve each distinct host once; do not allow page markup to target LAN services.
        def allowed(candidate):
            host = urlparse(candidate).netloc
            if host not in hosts:
                try:
                    public_url(candidate)
                    hosts[host] = True
                except ExtractionError:
                    hosts[host] = False
            return hosts[host]
        if not allowed(source):
            continue
        if poster and not allowed(poster):
            poster = None
        ext = extension(source)
        mode = "ytdlp" if ext in {"m3u8", "mpd"} else "direct"
        if ext not in IMAGES | VIDEOS:
            # Extensionless direct URLs are common on image CDNs.
            import mimetypes
            ext = (mimetypes.guess_extension(content_type) or "").lstrip(".") if source == final else ""
            ext = ext or ("jpg" if kind == "image" else "mp4")
        quality = Quality("Original", mode, url=source, headers=headers.copy(), ext=ext)
        media.append(Media(kind, [quality], thumbnail=source if kind == "image" else poster,
                           thumb_headers=headers.copy(), width=width, height=height, page_url=source))
        if len(media) >= MAX_ITEMS:
            break
    if not media:
        raise ExtractionError("No downloadable images or videos found. The page may require login or load its media with JavaScript.")
    return Result("web", " ".join(parser.title.split())[:200] or urlparse(final).hostname or "Web media",
                  None, media, hashlib.sha256(final.encode()).hexdigest()[:12])
