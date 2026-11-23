import io
import unittest
import zipfile
from unittest.mock import patch

import httpx
from fastapi.testclient import TestClient

from app.extractors import ExtractionError, extract
from app.main import app
from app.web_media import extract_web, public_url


class WebMediaTests(unittest.TestCase):
    def setUp(self):
        self.dns = patch("app.web_media.socket.getaddrinfo", return_value=[
            (2, 1, 6, "", ("93.184.216.34", 443))])
        self.dns.start()
        self.addCleanup(self.dns.stop)

    def scan(self, body, content_type="text/html", url="https://example.com/page"):
        original = httpx.Client
        transport = httpx.MockTransport(lambda r: httpx.Response(200, text=body, headers={"content-type": content_type}))
        with patch("app.web_media.httpx.Client", side_effect=lambda **kw: original(transport=transport, **kw)):
            return extract_web(url)

    def test_html_media_and_existing_download_flow(self):
        result = self.scan('''<title>My &amp; media</title>
            <base href="/assets/"><img src="a.png" width="640" height="480">
            <img data-src="b.webp"><img src="a.png">
            <picture><source srcset="small.jpg 320w, large.jpg 1200w"></picture>
            <video poster="poster.jpg"><source src="movie.webm"></video>
            <a href="original.avif">Original</a><div style="background: url(bg.png)"></div>''')
        self.assertEqual(result.title, "My & media")
        self.assertEqual(len(result.media), 6)
        self.assertEqual(result.media[0].qualities[0].url, "https://example.com/assets/a.png")
        self.assertEqual(result.media[0].width, 640)
        video = next(m for m in result.media if m.kind == "video")
        self.assertTrue(video.thumbnail.endswith("poster.jpg"))
        self.assertTrue(video.qualities[0].url.endswith("movie.webm"))
        client = TestClient(app)
        with patch("app.main.extract_web", return_value=result):
            response = client.post("/api/analyze", json={"url": "https://example.com/page"})
        self.assertEqual(response.status_code, 200)
        data = response.json()
        self.assertEqual(len(data["items"]), 6)
        transport = httpx.MockTransport(lambda r: httpx.Response(200, stream=httpx.ByteStream(b"media"), headers={"content-type": "image/png"}))
        original_async, original_sync = httpx.AsyncClient, httpx.Client
        with patch("app.main.httpx.AsyncClient", side_effect=lambda **kw: original_async(transport=transport, **kw)):
            downloaded = client.get(f'/api/download/{data["token"]}/0')
            self.assertEqual(downloaded.content, b"media")
            self.assertIn(".png", downloaded.headers["content-disposition"])
            self.assertEqual(client.get(data["items"][0]["preview"]).content, b"media")
        with patch("app.main.httpx.Client", side_effect=lambda **kw: original_sync(transport=transport, **kw)):
            bundle = client.get(f'/api/zip/{data["token"]}?kind=image')
        with zipfile.ZipFile(io.BytesIO(bundle.content)) as archive:
            self.assertEqual(len(archive.namelist()), 5)

    def test_extensionless_direct_media(self):
        result = self.scan("image bytes", "image/png", "https://example.com/content?id=1")
        self.assertEqual(result.media[0].qualities[0].ext, "png")
        self.assertEqual(result.media[0].kind, "image")

    def test_manifest_uses_video_downloader(self):
        result = self.scan('<video src="/stream.m3u8"></video>')
        self.assertEqual(result.media[0].qualities[0].mode, "ytdlp")
        self.assertEqual(result.media[0].page_url, "https://example.com/stream.m3u8")

    def test_empty_page_explains_limitations(self):
        with self.assertRaisesRegex(ExtractionError, "JavaScript"):
            self.scan("<script>loadMedia()</script>")

    def test_item_limit(self):
        result = self.scan("".join(f'<img src="/{i}.jpg">' for i in range(220)))
        self.assertEqual(len(result.media), 200)

    def test_page_size_limit(self):
        with self.assertRaisesRegex(ExtractionError, "too large"):
            self.scan("x" * (5 * 1024 * 1024 + 1))

    def test_social_links_keep_existing_extractor(self):
        from app.extractors import Media, Quality, Result
        result = Result("youtube", "Video", None, [Media("video", [Quality("Best", "ytdlp")])])
        with patch("app.extractors.strategy_ytdlp", return_value=result):
            # Strategies hold function references, so replace the registry entry.
            with patch.dict("app.extractors.STRATEGIES", {"youtube": [lambda *_: result]}):
                self.assertIs(extract("https://youtube.com/watch?v=abc"), result)
        with patch("app.main.extract", return_value=result) as social, patch("app.main.extract_web") as scanner:
            response = TestClient(app).post("/api/analyze", json={"url": "https://youtube.com/watch?v=abc"})
            self.assertEqual(response.status_code, 200)
            social.assert_called_once_with("https://youtube.com/watch?v=abc")
            scanner.assert_not_called()

    def test_private_urls_and_schemes_rejected(self):
        for address in ("127.0.0.1", "192.168.1.1", "100.64.0.1", "::1"):
            with patch("app.web_media.socket.getaddrinfo", return_value=[(2, 1, 6, "", (address, 80))]):
                with self.assertRaises(ExtractionError):
                    public_url("http://internal.test")
        for url in ("file:///etc/passwd", "https://user:password@example.com", "http://"):
            with self.assertRaises(ExtractionError):
                public_url(url)

    def test_redirects_are_checked(self):
        original = httpx.Client
        transport = httpx.MockTransport(lambda r: httpx.Response(302, headers={"location": "http://127.0.0.1/private"}))
        def lookup(host, *args, **kwargs):
            return [(2, 1, 6, "", ("127.0.0.1" if host == "127.0.0.1" else "93.184.216.34", 80))]
        with patch("app.web_media.socket.getaddrinfo", side_effect=lookup), patch(
            "app.web_media.httpx.Client", side_effect=lambda **kw: original(transport=transport, **kw)
        ):
            with self.assertRaises(ExtractionError):
                extract_web("https://example.com")

    def test_unknown_sites_route_to_web_scanner(self):
        result = self.scan('<img src="/image.png">')
        with patch("app.main.extract_web", return_value=result) as scanner, patch("app.main.extract") as social:
            response = TestClient(app).post("/api/analyze", json={"url": "example.com/photos"})
            self.assertEqual(response.status_code, 200)
            scanner.assert_called_once_with("https://example.com/photos")
            social.assert_not_called()


if __name__ == "__main__":
    unittest.main()
