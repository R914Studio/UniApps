"""Media extraction for UNIDOWN.

Each supported platform has an ordered list of strategies. Strategies are tried
in turn and the first one that yields media wins. No logins / cookies are used:
everything relies on publicly reachable data.
"""

from __future__ import annotations

import html as htmllib
import io
import json
import logging
import re
from dataclasses import dataclass, field
from typing import Callable
from urllib.parse import parse_qs, quote, urlparse

import httpx

log = logging.getLogger("unidown")

BROWSER_UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36"
)
VIDEO_EXTS = {"mp4", "webm", "mov", "m4v", "mkv"}


class ExtractionError(Exception):
    """Raised with a user-facing message when nothing could be extracted."""


# --------------------------------------------------------------------------- #
# Data model
# --------------------------------------------------------------------------- #
@dataclass
class Quality:
    label: str
    # "direct": stream `url` with `headers`; "ytdlp": run yt-dlp with `selector`
    mode: str
    url: str | None = None
    headers: dict = field(default_factory=dict)
    selector: str | None = None
    ext: str = "mp4"


@dataclass
class Media:
    kind: str  # "video" | "image"
    qualities: list[Quality]
    thumbnail: str | None = None
    thumb_headers: dict = field(default_factory=dict)
    width: int | None = None
    height: int | None = None
    duration: float | None = None
    # yt-dlp re-download information
    page_url: str | None = None
    playlist_index: int | None = None


@dataclass
class Result:
    platform: str
    title: str
    author: str | None
    media: list[Media]
    id: str = "media"


# --------------------------------------------------------------------------- #
# Platform detection
# --------------------------------------------------------------------------- #
PLATFORMS = {
    "tiktok": ("tiktok.com",),
    "instagram": ("instagram.com", "instagr.am"),
    "facebook": ("facebook.com", "fb.watch", "fb.com", "fb.me"),
    "x": ("x.com", "twitter.com", "t.co", "fxtwitter.com", "vxtwitter.com", "fixupx.com"),
    "snapchat": ("snapchat.com",),
    "youtube": ("youtube.com", "youtu.be", "youtube-nocookie.com"),
    "pinterest": ("pin.it",),  # plus every pinterest.<country> domain, see below
}
_PINTEREST_HOST = re.compile(r"(^|\.)pinterest\.(com|[a-z]{2}|co\.[a-z]{2}|com\.[a-z]{2})$")


def detect_platform(url: str) -> str | None:
    try:
        host = (urlparse(url).hostname or "").lower()
    except ValueError:
        return None
    for name, domains in PLATFORMS.items():
        if any(host == d or host.endswith("." + d) for d in domains):
            return name
    if _PINTEREST_HOST.search(host):
        return "pinterest"
    return None


def normalize_url(raw: str) -> str:
    raw = raw.strip()
    # Pull the first URL out of pasted text ("Check this out https://...")
    m = re.search(r"https?://\S+", raw)
    if m:
        raw = m.group(0)
    elif not raw.startswith(("http://", "https://")):
        raw = "https://" + raw
    return raw.rstrip(").,;'\"")


# --------------------------------------------------------------------------- #
# Helpers
# --------------------------------------------------------------------------- #
def _client(ua: str = BROWSER_UA) -> httpx.Client:
    return httpx.Client(
        headers={"User-Agent": ua, "Accept-Language": "en-US,en;q=0.9"},
        follow_redirects=True,
        timeout=20,
    )


def _ext_from_url(url: str, default: str) -> str:
    path = urlparse(url).path
    m = re.search(r"\.([a-zA-Z0-9]{2,5})$", path)
    return m.group(1).lower() if m else default


def _ffmpeg() -> str | None:
    try:
        import imageio_ffmpeg

        return imageio_ffmpeg.get_ffmpeg_exe()
    except Exception:  # pragma: no cover - optional dependency
        return None


# --------------------------------------------------------------------------- #
# Strategy: yt-dlp
# --------------------------------------------------------------------------- #
def _height_label(h: int) -> str:
    return f"{h}p"


# iOS Photos only accepts H.264/H.265 video with AAC audio. Facebook (and
# sometimes Instagram) serve their sharpest streams as AV1/VP9, so prefer
# compatible codecs first and only fall back to anything else (which then
# gets converted after download, see main._make_ios_compatible).
_COMPAT_V = "[vcodec~=?'^(avc|h264|hvc|hev|h265)']"
_COMPAT_A = "[acodec~='^(mp4a|aac)']"


def compat_selector(max_height: int | None = None) -> str:
    cap = f"[height<=?{max_height}]" if max_height else ""
    exact = f"[height={max_height}]" if max_height else None
    return "/".join(s for s in [
        f"bv{exact}{_COMPAT_V}+ba" if exact else None,  # picked resolution, compatible
        f"b{exact}{_COMPAT_V}" if exact else None,
        f"bv{exact}+ba" if exact else None,            # picked resolution, any codec (converted)
        f"bv{cap}{_COMPAT_V}+ba{_COMPAT_A}",  # compatible DASH video + AAC audio
        f"bv{cap}{_COMPAT_V}+ba",
        f"b{cap}{_COMPAT_V}",                 # compatible single file
        f"b{cap}",                            # single file, codec unknown (e.g. Facebook "hd")
        f"bv*{cap}+ba",                       # anything (converted afterwards)
        "b",
    ] if s)


def _ytdlp_entry_to_media(
    entry: dict, page_url: str, index: int | None, compat_heights_only: bool = False
) -> Media | None:
    formats = [f for f in (entry.get("formats") or []) if f.get("url")]
    thumbs = sorted(
        (t for t in (entry.get("thumbnails") or []) if t.get("url")),
        key=lambda t: ((t.get("width") or 0) * (t.get("height") or 0), t.get("preference") or 0),
    )
    best_thumb = thumbs[-1]["url"] if thumbs else entry.get("thumbnail")

    video_formats = [f for f in formats if (f.get("vcodec") or "none") != "none" or f.get("ext") in VIDEO_EXTS]
    if not video_formats:
        # yt-dlp found the post but no playable video -> it's an image
        if not best_thumb:
            return None
        ext = _ext_from_url(best_thumb, "jpg")
        if ext not in {"jpg", "jpeg", "png", "webp", "heic", "gif"}:
            ext = "jpg"
        headers = (thumbs[-1].get("http_headers") if thumbs else None) or {"User-Agent": BROWSER_UA}
        return Media(
            kind="image",
            qualities=[Quality("Original", "direct", url=best_thumb, headers=headers, ext=ext)],
            thumbnail=best_thumb,
            thumb_headers=headers,
            width=entry.get("width"),
            height=entry.get("height"),
        )

    listed = video_formats
    if compat_heights_only:
        # Only offer sizes that already exist as H.264/H.265, so no slow re-encode is needed
        # (YouTube's 1440p/4K are VP9/AV1 only, which iOS Photos won't accept).
        compat = [f for f in video_formats if re.match(r"(avc|h264|hvc|hev|h265)", f.get("vcodec") or "")]
        listed = compat or video_formats
    heights = sorted({f["height"] for f in listed if f.get("height")}, reverse=True)
    # Label by the short side so portrait 720x1280 reads "720p", not "1280p"
    short_side = {f["height"]: min(f["height"], f.get("width") or f["height"]) for f in video_formats if f.get("height")}
    width, height = entry.get("width"), entry.get("height")
    if listed is not video_formats and heights:
        # show the size of the best option actually offered, not the unconvertible 4K one
        top = max((f for f in listed if f.get("height") == heights[0]), key=lambda f: f.get("width") or 0)
        width, height = top.get("width"), top.get("height")
    qualities = [Quality("Best", "ytdlp", selector=compat_selector())]
    for h in heights[:5]:
        qualities.append(Quality(_height_label(short_side[h]), "ytdlp", selector=compat_selector(h)))
    return Media(
        kind="video",
        qualities=qualities,
        thumbnail=best_thumb,
        thumb_headers={"User-Agent": BROWSER_UA},
        width=width,
        height=height or (heights[0] if heights else None),
        duration=entry.get("duration"),
        page_url=page_url,
        playlist_index=index,
    )


def ytdlp_options(extra: dict | None = None) -> dict:
    opts = {
        "quiet": True,
        "no_warnings": True,
        "noprogress": True,
        "skip_download": True,
        "ignore_no_formats_error": True,  # keeps image-only posts alive
        "socket_timeout": 20,
        "http_headers": {"User-Agent": BROWSER_UA},
    }
    ff = _ffmpeg()
    if ff:
        opts["ffmpeg_location"] = ff
    if extra:
        opts.update(extra)
    return opts


def strategy_ytdlp(url: str, platform: str) -> Result | None:
    import yt_dlp

    is_youtube = platform == "youtube"
    # A watch?v=...&list=... link means "this video", not the whole playlist
    with yt_dlp.YoutubeDL(ytdlp_options({"noplaylist": True} if is_youtube else None)) as ydl:
        info = ydl.extract_info(url, download=False)
    if not info:
        return None
    info = ydl.sanitize_info(info)
    page_url = info.get("webpage_url") or url

    media: list[Media] = []
    entries = info.get("entries")
    if entries:
        for i, entry in enumerate(entries, start=1):
            if entry:
                m = _ytdlp_entry_to_media(entry, page_url, i, is_youtube)
                if m:
                    media.append(m)
    else:
        m = _ytdlp_entry_to_media(info, page_url, None, is_youtube)
        if m:
            media.append(m)
    # Some extractors (e.g. TikTok photo posts) list slides as extra images
    for img in info.get("images") or []:
        if isinstance(img, dict) and img.get("url"):
            media.append(_image(img["url"], img.get("width"), img.get("height")))
    # TikTok videos have a cover photo; offer it as a downloadable image too.
    if platform == "tiktok" and not entries and media and all(m.kind == "video" for m in media):
        covers = {t.get("id"): t["url"] for t in info.get("thumbnails") or [] if t.get("url")}
        # "cover" is full video resolution; "originCover" is slightly smaller;
        # "dynamicCover" is a low-res animated WebP, so it's skipped.
        cover = covers.get("cover") or covers.get("originCover")
        if cover:
            media.append(_image(cover, ext="jpg"))

    if not media:
        return None
    return Result(
        platform=platform,
        title=_clean_title(info.get("title") or info.get("description")),
        author=info.get("uploader") or info.get("channel") or info.get("uploader_id"),
        media=media,
        id=str(info.get("id") or "media"),
    )


# --------------------------------------------------------------------------- #
# Strategy: gallery-dl (great for image posts / carousels / TikTok slides)
# --------------------------------------------------------------------------- #
IMAGE_EXTS = {"jpg", "jpeg", "png", "webp", "heic", "gif", "avif"}
_gdl_patched = False


def _patch_gallerydl() -> None:
    """gallery-dl's Facebook parser cuts names/captions at the first quote; if the
    text contains an escaped quote (\\") the leftover trailing backslash crashes
    its unicode decoder and the whole photo is lost. Make that decode tolerant."""
    global _gdl_patched
    if _gdl_patched:
        return
    _gdl_patched = True
    try:
        from gallery_dl.extractor import facebook
    except Exception:  # noqa: BLE001
        return
    original = facebook.FacebookExtractor.decode_all

    def decode_all(self, txt):
        try:
            return original(self, txt)
        except UnicodeDecodeError:
            trimmed = txt.rstrip("\\") if (len(txt) - len(txt.rstrip("\\"))) % 2 else txt
            try:
                return original(self, trimmed)
            except Exception:  # noqa: BLE001
                return trimmed

    facebook.FacebookExtractor.decode_all = decode_all


def strategy_gallerydl(url: str, platform: str, _depth: int = 0) -> Result | None:
    from gallery_dl import config, extractor, job

    _patch_gallerydl()
    if not extractor.find(url):
        return None
    config.clear()
    config.set(("extractor",), "user-agent", BROWSER_UA)
    config.set(("extractor",), "timeout", 20)
    config.set(("extractor", "tiktok"), "videos", True)
    config.set(("extractor",), "image-range", "1-60")  # don't crawl whole albums

    dj = job.DataJob(url, file=io.StringIO())
    dj.run()

    media: list[Media] = []
    title, author, post_id, album_title = None, None, None, None
    queued: list[str] = []
    for msg in dj.data:
        if msg and msg[0] == 2 and isinstance(msg[1], dict):  # Message.Directory
            album_title = album_title or msg[1].get("title")
        if msg and msg[0] == 6 and isinstance(msg[1], str):  # Message.Queue: e.g. short link -> real post
            queued.append(msg[1])
        if not msg or msg[0] != 3:  # Message.Url == 3
            continue
        file_url, kw = msg[1], msg[2] if len(msg) > 2 else {}
        if not isinstance(file_url, str) or not file_url.startswith("http"):
            continue
        ext = (kw.get("extension") or _ext_from_url(file_url, "jpg")).lower()
        title = title or kw.get("description") or kw.get("caption") or kw.get("content") or kw.get("title")
        if not author:
            a = kw.get("author") or kw.get("user") or kw.get("pinner") or {}
            author = kw.get("username") or (
                a.get("name") or a.get("full_name") or a.get("nickname") or a.get("nick") or a.get("uniqueId")
                or a.get("username") if isinstance(a, dict) else None
            )
        post_id = post_id or kw.get("post_id") or kw.get("id") or kw.get("tweet_id")
        headers = {"User-Agent": BROWSER_UA}
        if ext in VIDEO_EXTS:
            media.append(
                Media(
                    kind="video",
                    qualities=[Quality("Original", "direct", url=file_url, headers=headers, ext=ext)],
                    thumbnail=kw.get("display_url") or kw.get("thumbnail"),
                    thumb_headers=headers,
                    width=kw.get("width"),
                    height=kw.get("height"),
                )
            )
        elif ext in IMAGE_EXTS:
            media.append(_image(file_url, kw.get("width"), kw.get("height"), ext=ext))
        # anything else (e.g. the MP3 soundtrack of a TikTok photo post) is skipped

    if not media and queued and _depth == 0:
        return strategy_gallerydl(queued[0], platform, _depth=1)
    if not media:
        return None
    return Result(platform, _clean_title(title or album_title), author, media, id=str(post_id or "media"))


# --------------------------------------------------------------------------- #
# Strategy: Facebook post pages (group posts, /posts/ links)
# --------------------------------------------------------------------------- #
# Facebook answers 400 to requests that don't look like a real browser navigation.
_FB_NAV_HEADERS = {
    "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    "Sec-Fetch-Dest": "document",
    "Sec-Fetch-Mode": "navigate",
    "Sec-Fetch-Site": "none",
    "Sec-Fetch-User": "?1",
    "Upgrade-Insecure-Requests": "1",
}


def _fb_json_str(s: str) -> str:
    try:
        return json.loads(f'"{s}"')
    except ValueError:
        return s.replace("\\/", "/")


def strategy_facebook_post(url: str, platform: str) -> Result | None:
    """yt-dlp can't parse (public) group posts and gallery-dl doesn't support them.
    Read the post page, find the post's own photos / videos and hand each one to the
    extractors that do handle single photo / video links."""
    parsed = urlparse(url)
    post_m = re.search(r"/(?:permalink|posts)/(\d+)", parsed.path) or re.search(
        r"(?:story_fbid|multi_permalinks)=(\d+)", parsed.query
    )
    if not post_m:
        return None
    post_id = post_m.group(1)
    page_url = f"https://www.facebook.com{parsed.path}"
    with _client() as c:
        r = c.get(page_url, headers=_FB_NAV_HEADERS)
    if r.status_code != 200:
        log.info("Facebook post page %s returned %s", page_url, r.status_code)
        return None
    page = r.text

    # The post's own photos link to photo.php?fbid=<photo>&set=gm.<post> (or pcb.<post>
    # for multi-photo posts); photos in comments or suggested posts don't.
    photo_ids: list[str] = []
    for pid in re.findall(
        rf"photo\.php\?fbid=(\d+)&(?:amp;)?set=(?:gm|pcb)\.{post_id}\b", page
    ):
        if pid not in photo_ids:
            photo_ids.append(pid)
    video_ids: list[str] = []
    for vid in re.findall(r'"__typename":"Video"(?:,"__is\w+":"Video")?,"id":"(\d+)"', page):
        if vid not in video_ids:
            video_ids.append(vid)
    if not photo_ids and not video_ids:
        # e.g. single-photo posts without a set= link: fall back to the attachment ids
        photo_ids = list(dict.fromkeys(
            re.findall(r'"media":\{"__typename":"Photo"(?:,"__is\w+":"Photo")?,"id":"(\d+)"', page)
        ))
    # Preview images keyed by photo id, used if the full-size lookup fails
    previews = {
        m.group(1): _fb_json_str(m.group(2))
        for m in re.finditer(r'"id":"(\d+)"[^{}]{0,2000}?"photo_image":\{"uri":"([^"]+)"', page)
    }
    fallback_preview = _og(page, "og:image")

    media: list[Media] = []
    title = author = None
    for pid in photo_ids[:60]:
        res = None
        try:
            res = strategy_gallerydl(f"https://www.facebook.com/photo.php?fbid={pid}", platform)
        except Exception as exc:  # noqa: BLE001
            log.info("Full-size lookup failed for Facebook photo %s: %s", pid, exc)
        if res and res.media:
            media.extend(res.media)
            title, author = title or res.title, author or res.author
        elif previews.get(pid) or (len(photo_ids) == 1 and fallback_preview):
            media.append(_image(previews.get(pid) or fallback_preview, ext="jpg"))
    for vid in video_ids[:10]:
        try:
            res = strategy_ytdlp(f"https://www.facebook.com/watch/?v={vid}", platform)
        except Exception as exc:  # noqa: BLE001
            log.info("Couldn't extract Facebook video %s: %s", vid, exc)
            continue
        if res and res.media:
            media.extend(res.media)
            title, author = title or res.title, author or res.author

    if not media:
        return None
    if not title or title == "Untitled post" or title.startswith("Photos from "):
        msg = re.search(r'"message":\{"text":"((?:[^"\\]|\\.)*)"', page)
        if msg:
            title = _fb_json_str(msg.group(1))
    return Result(platform, _clean_title(title or _og(page, "og:title")), author, media, id=post_id)


# --------------------------------------------------------------------------- #
# Strategy: FxTwitter public API (X / Twitter, no login needed)
# --------------------------------------------------------------------------- #
def strategy_fxtwitter(url: str, platform: str) -> Result | None:
    with _client() as c:
        if urlparse(url).hostname in ("t.co",):
            url = str(c.get(url).url)
        m = re.search(r"/status(?:es)?/(\d+)", url)
        if not m:
            return None
        tweet_id = m.group(1)
        r = c.get(f"https://api.fxtwitter.com/status/{tweet_id}")
        if r.status_code != 200:
            return None
        tweet = r.json().get("tweet") or {}

    all_media = (tweet.get("media") or {}).get("all") or []
    media: list[Media] = []
    for item in all_media:
        mtype, murl = item.get("type"), item.get("url")
        if not murl:
            continue
        if mtype == "photo":
            orig = re.sub(r"\?.*$", "", murl)
            fmt_m = re.search(r"\.(jpg|jpeg|png|webp)$", orig)
            if fmt_m:
                base = orig[: -len(fmt_m.group(0))]
                full = f"{base}?format={fmt_m.group(1)}&name=orig"
            else:
                full = murl
            media.append(_image(full, item.get("width"), item.get("height"), ext=fmt_m.group(1) if fmt_m else "jpg", thumb=murl))
        elif mtype in ("video", "gif"):
            variants = [
                v for v in (item.get("formats") or item.get("variants") or [])
                if (v.get("container") == "mp4" or ".mp4" in (v.get("url") or ""))
            ]
            variants.sort(key=lambda v: v.get("bitrate") or 0, reverse=True)
            qualities: list[Quality] = []
            seen = set()
            for v in variants:
                res = re.search(r"/(\d+)x(\d+)/", v.get("url", ""))
                label = f"{min(int(res.group(1)), int(res.group(2)))}p" if res else f"{(v.get('bitrate') or 0)//1000} kbps"
                if label in seen:
                    continue
                seen.add(label)
                qualities.append(Quality(label, "direct", url=v["url"], headers={"User-Agent": BROWSER_UA}))
            if not qualities:
                qualities = [Quality("Best", "direct", url=murl, headers={"User-Agent": BROWSER_UA})]
            else:
                qualities[0].label = f"Best ({qualities[0].label})"
            media.append(
                Media(
                    kind="video",
                    qualities=qualities,
                    thumbnail=item.get("thumbnail_url"),
                    thumb_headers={"User-Agent": BROWSER_UA},
                    width=item.get("width"),
                    height=item.get("height"),
                    duration=item.get("duration"),
                )
            )
    if not media:
        return None
    author = (tweet.get("author") or {}).get("screen_name")
    return Result(platform, _clean_title(tweet.get("text")), f"@{author}" if author else None, media, id=tweet_id)


# --------------------------------------------------------------------------- #
# Strategy: Snapchat (__NEXT_DATA__ on public story / spotlight pages)
# --------------------------------------------------------------------------- #
def _snapchat_page(url: str) -> tuple[int, str, str]:
    """Fetch a Snapchat page as (status, final URL, HTML). Snapchat answers 403 to
    Spotlight and profile pages unless the TLS handshake looks like a real browser,
    so use curl_cffi's Chrome impersonation when it is installed."""
    try:
        from curl_cffi import requests as cffi_requests
    except ImportError:
        cffi_requests = None
    if cffi_requests is not None:
        try:
            r = cffi_requests.get(url, impersonate="chrome", timeout=20, allow_redirects=True)
            if r.status_code != 403:
                return r.status_code, str(r.url), r.text
        except Exception as exc:  # noqa: BLE001 - fall back to httpx
            log.info("curl_cffi fetch failed for %s: %s", url, exc)
    with _client() as c:
        r = c.get(url)
    return r.status_code, str(r.url), r.text


def strategy_snapchat(url: str, platform: str) -> Result | None:
    status, final_url, page = _snapchat_page(url)
    if status != 200 or detect_platform(final_url) != "snapchat":
        return None
    media: list[Media] = []
    seen: set[str] = set()
    headers = {"User-Agent": BROWSER_UA}

    def add(kind: str, murl: str | None, thumb: str | None = None, w=None, h=None):
        if not murl or not murl.startswith("http"):
            return
        key = murl.split("?")[0]
        if key in seen:
            return
        seen.add(key)
        if kind == "video":
            media.append(Media("video", [Quality("Original", "direct", url=murl, headers=headers)], thumb, headers, w, h))
        else:
            media.append(_image(murl, w, h, ext="jpg", thumb=thumb))

    def val(x):
        return x.get("value") if isinstance(x, dict) else x

    def add_snap(node: dict):
        su = node.get("snapUrls") or {}
        if isinstance(su, dict) and su.get("mediaUrl"):
            add("video" if node.get("snapMediaType") == 1 else "image", su["mediaUrl"], val(su.get("mediaPreviewUrl")))

    # 1) Profile / story pages (pages router): __NEXT_DATA__ with snapList
    m = re.search(r'<script id="__NEXT_DATA__"[^>]*>(.*?)</script>', page, re.S)
    if m:
        pp = (json.loads(m.group(1)).get("props") or {}).get("pageProps") or {}
        story = pp.get("story") or {}
        for snap in story.get("snapList") or []:
            add_snap(snap)
        if not media:  # e.g. highlight pages: walk everything, capped
            def walk(node):
                if len(media) >= 60:
                    return
                if isinstance(node, dict):
                    add_snap(node)
                    for v in node.values():
                        walk(v)
                elif isinstance(node, list):
                    for v in node:
                        walk(v)
            walk(pp)

    # 2) Spotlight pages (app router): schema.org JSON-LD VideoObject
    if not media:
        for block in re.findall(r'<script[^>]+application/ld\+json[^>]*>(.*?)</script>', page, re.S):
            try:
                ld = json.loads(block)
            except ValueError:
                continue
            for obj in ld if isinstance(ld, list) else [ld]:
                if not isinstance(obj, dict):
                    continue
                kind = "video" if obj.get("@type") == "VideoObject" else "image" if obj.get("@type") == "ImageObject" else None
                if kind:
                    thumb = obj.get("thumbnailUrl")
                    add(kind, obj.get("contentUrl"), thumb[0] if isinstance(thumb, list) else val(thumb), obj.get("width"), obj.get("height"))

    if not media:
        return None
    sid = re.search(r"/(?:spotlight|highlight|add)/([^/?#]+)", final_url) or re.search(r"/@([^/?#]+)", final_url)
    title = _og(page, "og:title") or "Snapchat"
    return Result(platform, _clean_title(title), None, media, id=sid.group(1)[:24] if sid else "snap")


# --------------------------------------------------------------------------- #
# Strategy: OpenGraph tags (last resort, works for many public pages)
# --------------------------------------------------------------------------- #
def _og(page: str, prop: str) -> str | None:
    for pat in (
        rf'<meta[^>]+(?:property|name)=["\']{re.escape(prop)}["\'][^>]+content=["\']([^"\']+)["\']',
        rf'<meta[^>]+content=["\']([^"\']+)["\'][^>]+(?:property|name)=["\']{re.escape(prop)}["\']',
    ):
        m = re.search(pat, page, re.I)
        if m:
            return htmllib.unescape(m.group(1))
    return None


def strategy_opengraph(url: str, platform: str) -> Result | None:
    with _client() as c:
        r = c.get(url)
    if r.status_code != 200:
        return None
    page = r.text
    media: list[Media] = []
    video = _og(page, "og:video:secure_url") or _og(page, "og:video:url") or _og(page, "og:video")
    image = _og(page, "og:image") or _og(page, "twitter:image")
    if image and "/images/default-preview/" in image:
        image = None  # Snapchat's generic logo, shown when the post isn't public on the web
    headers = {"User-Agent": BROWSER_UA}
    vtype = _og(page, "og:video:type") or ""
    is_file = vtype.startswith("video/") or _ext_from_url(video or "", "mp4") in VIDEO_EXTS
    if video and video.startswith("http") and is_file and "/embed" not in video:
        media.append(Media("video", [Quality("Original", "direct", url=video, headers=headers)], image, headers))
    elif image and image.startswith("http"):
        media.append(_image(image))
    if not media:
        return None
    return Result(platform, _clean_title(_og(page, "og:title") or _og(page, "og:description")), None, media)


# --------------------------------------------------------------------------- #
# Orchestration
# --------------------------------------------------------------------------- #
def _image(url: str, w=None, h=None, ext: str | None = None, thumb: str | None = None) -> Media:
    ext = (ext or _ext_from_url(url, "jpg")).lower()
    if ext not in {"jpg", "jpeg", "png", "webp", "heic", "gif", "avif"}:
        ext = "jpg"
    headers = {"User-Agent": BROWSER_UA}
    return Media(
        kind="image",
        qualities=[Quality("Original", "direct", url=url, headers=headers, ext=ext)],
        thumbnail=thumb or url,
        thumb_headers=headers,
        width=w,
        height=h,
    )


def _clean_title(text: str | None) -> str:
    if not text:
        return "Untitled post"
    text = re.sub(r"\s+", " ", text).strip()
    return text[:140] + ("…" if len(text) > 140 else "")


STRATEGIES: dict[str, list[Callable[[str, str], Result | None]]] = {
    "x": [strategy_fxtwitter, strategy_ytdlp, strategy_gallerydl],
    "tiktok": [strategy_ytdlp, strategy_gallerydl, strategy_opengraph],
    "instagram": [strategy_ytdlp, strategy_gallerydl, strategy_opengraph],
    "facebook": [strategy_ytdlp, strategy_gallerydl, strategy_facebook_post, strategy_opengraph],
    "snapchat": [strategy_snapchat, strategy_ytdlp, strategy_opengraph],
    "youtube": [strategy_ytdlp],
    # gallery-dl returns image pins at original size and skips video pins (they're HLS),
    # which yt-dlp then handles.
    "pinterest": [strategy_gallerydl, strategy_ytdlp, strategy_opengraph],
}


def _canonical_facebook(url: str) -> str:
    """Old-style story.php / permalink.php links (often from m.facebook.com) now
    return 400/404 and confuse the extractors; rewrite them to /{id}/posts/{post}."""
    parsed = urlparse(url)
    if parsed.path.rstrip("/") not in ("/story.php", "/permalink.php"):
        return url
    qs = parse_qs(parsed.query)
    post = (qs.get("story_fbid") or [""])[0]
    owner = (qs.get("id") or [""])[0]
    if not (re.fullmatch(r"[\w.-]+", post) and re.fullmatch(r"[\w.-]+", owner)):
        return url
    final = f"https://www.facebook.com/{quote(owner)}/posts/{quote(post)}"
    log.info("Rewrote %s -> %s", url, final)
    return final


def _resolve_short_link(url: str, platform: str) -> str:
    """Expand share links like vt.tiktok.com/XXXX so every strategy sees the real post URL."""
    if platform == "facebook":
        return _canonical_facebook(url)
    parsed = urlparse(url)
    host = (parsed.hostname or "").lower()
    is_short = (platform == "tiktok" and (
        host in ("vt.tiktok.com", "vm.tiktok.com") or parsed.path.startswith("/t/")
    )) or (platform == "pinterest" and host == "pin.it")
    if not is_short:
        return url
    try:
        with _client() as c, c.stream("GET", url) as r:
            final = str(r.url)
    except httpx.HTTPError as exc:
        log.info("Couldn't expand short link %s: %s", url, exc)
        return url
    if detect_platform(final) != platform:
        return url
    if platform in ("tiktok", "pinterest"):
        final = re.sub(r"[?#].*$", "", final)  # drop tracking parameters
    if platform == "pinterest":
        final = re.sub(r"/sent/?$", "/", final)  # pin.it -> /pin/<id>/sent/
    log.info("Expanded %s -> %s", url, final)
    return final


def extract(raw_url: str) -> Result:
    url = normalize_url(raw_url)
    platform = detect_platform(url)
    if not platform:
        raise ExtractionError(
            "Unsupported link. Paste a TikTok, Instagram, Facebook, X (Twitter), Snapchat, YouTube or Pinterest URL."
        )
    url = _resolve_short_link(url, platform)

    errors: list[str] = []
    best: Result | None = None
    for strat in STRATEGIES[platform]:
        try:
            res = strat(url, platform)
        except Exception as exc:  # noqa: BLE001 - try the next strategy
            log.info("%s failed for %s: %s", strat.__name__, url, exc)
            errors.append(f"{strat.__name__}: {exc}")
            continue
        if not (res and res.media):
            continue
        log.info("%s found %d items for %s", strat.__name__, len(res.media), url)
        if best is None or len(res.media) > len(best.media):
            if best and res.title == "Untitled post":
                res.title, res.author = best.title, res.author or best.author
            best = res
        # A result with a video is authoritative. An image-only result may be a
        # cover thumbnail of a slideshow, so let later strategies try for more.
        if any(m.kind == "video" for m in best.media) or strat is STRATEGIES[platform][-1]:
            break
        if strat not in (strategy_ytdlp,):
            break

    if best:
        return best

    log.warning("All strategies failed for %s: %s", url, errors)
    low = [e.lower() for e in errors]
    if platform == "tiktok" and any("comfortable for some audiences" in e or "age" in e and "log in" in e for e in low):
        raise ExtractionError(
            "TikTok marks this video as sensitive (age-restricted), so it can only be viewed "
            "by a logged-in account. UNIDOWN doesn't log in, so it can't download this one."
        )
    if any("login" in e or "log in" in e or "empty media response" in e for e in low):
        raise ExtractionError(
            "This post can't be fetched without logging in (common for Instagram photo posts). "
            "Videos and Reels usually work."
        )
    if platform == "snapchat":
        raise ExtractionError(
            "Snapchat isn't showing this snap on the web. It may be restricted, under review or "
            "only viewable in the Snapchat app. Try again later, or try another snap."
        )
    raise ExtractionError(
        "Couldn't find downloadable media at that link. Make sure the post is public and the URL is correct."
    )
