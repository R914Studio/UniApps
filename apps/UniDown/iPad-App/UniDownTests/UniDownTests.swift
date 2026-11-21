import XCTest
@testable import UniDown

final class LinkTextTests: XCTestCase {
    func testExtractsFirstURLFromSharedText() {
        XCTAssertEqual(LinkText.extractURL("Check this out https://www.tiktok.com/@a/video/1 wow"),
                       "https://www.tiktok.com/@a/video/1")
    }

    func testAddsSchemeWhenMissing() {
        XCTAssertEqual(LinkText.extractURL("  youtu.be/abc  "), "https://youtu.be/abc")
    }

    func testDetectsPlatforms() {
        XCTAssertEqual(LinkText.detect("https://vm.tiktok.com/ZMabc/"), "tiktok")
        XCTAssertEqual(LinkText.detect("https://www.instagram.com/p/xyz/"), "instagram")
        XCTAssertEqual(LinkText.detect("https://m.facebook.com/groups/1/permalink/2/?"), "facebook")
        XCTAssertEqual(LinkText.detect("https://fb.watch/abc"), "facebook")
        XCTAssertEqual(LinkText.detect("https://twitter.com/a/status/1"), "x")
        XCTAssertEqual(LinkText.detect("https://x.com/a/status/1"), "x")
        XCTAssertEqual(LinkText.detect("https://story.snapchat.com/s/abc"), "snapchat")
        XCTAssertEqual(LinkText.detect("https://youtu.be/abc"), "youtube")
        XCTAssertEqual(LinkText.detect("https://www.pinterest.co.uk/pin/1/"), "pinterest")
        XCTAssertEqual(LinkText.detect("https://pin.it/abc"), "pinterest")
        XCTAssertEqual(LinkText.detect("https://example.com/gallery"), "web")
    }

    func testRejectsNonHTTP() {
        XCTAssertNil(LinkText.detect("http://[bad"))
        XCTAssertNil(LinkText.detect("https://"))
    }
}

final class FormatTests: XCTestCase {
    func testDuration() {
        XCTAssertEqual(Format.duration(214), "3:34")
        XCTAssertEqual(Format.duration(5.4), "0:05")
        XCTAssertEqual(Format.duration(nil), "")
    }

    func testBytes() {
        XCTAssertEqual(Format.bytes(512), "512 B")
        XCTAssertEqual(Format.bytes(1536), "1.5 KB")
        XCTAssertEqual(Format.bytes(5 * 1024 * 1024), "5.0 MB")
    }

    func testProgressFractionSpansParts() {
        XCTAssertEqual(DownloadProgress(got: 50, total: 100, part: 1, parts: 2).fraction, 0.25)
        XCTAssertEqual(DownloadProgress(got: 100, total: 100, part: 2, parts: 2).fraction, 1)
        XCTAssertNil(DownloadProgress(got: 50, total: 0).fraction)
    }
}

final class DecodingTests: XCTestCase {
    func testDecodesAnalyzePayload() throws {
        let json = """
        {"token":"t","platform":"instagram","title":"Hello","author":null,"items":[
          {"index":0,"kind":"video","preview":{"url":"https://x/y.jpg","headers":{"User-Agent":"UA"}},
           "width":1080,"height":1920,"duration":12.5,"qualities":[{"id":0,"label":"Best"},{"id":1,"label":"720p"}]},
          {"index":1,"kind":"image","preview":null,"width":null,"height":null,"duration":null,
           "qualities":[{"id":0,"label":"Original"}]}]}
        """
        let r = try JSONDecoder().decode(AnalyzeResult.self, from: Data(json.utf8))
        XCTAssertEqual(r.items.count, 2)
        XCTAssertTrue(r.hasBothKinds)
        XCTAssertEqual(r.items[0].dimsLabel, "1080×1920")
        XCTAssertEqual(r.items[1].dimsLabel, "Image")
        XCTAssertEqual(r.foundMessage, "Found 1 video and 1 image.")
    }

    @MainActor func testHighestQualityIsDefaultAndLabelsFallBack() {
        let video = MediaItem(index: 0, kind: "video", preview: nil, width: nil, height: nil, duration: nil,
                              qualities: [QualityOption(id: 1, label: "2160p"), QualityOption(id: 2, label: "1080p")])
        XCTAssertEqual(video.defaultQuality, 1)
        XCTAssertEqual(video.dimsLabel, "2160p")
        XCTAssertFalse(video.needsSizeProbe)
        let image = MediaItem(index: 1, kind: "image", preview: nil, width: nil, height: nil, duration: nil,
                              qualities: [QualityOption(id: 0, label: "Original")])
        XCTAssertTrue(image.needsSizeProbe)
        XCTAssertEqual(image.dimsLabel(probed: PixelSize(width: 4032, height: 3024)), "4032×3024")
        let model = AppModel(engine: DemoEngine())
        XCTAssertEqual(model.quality(for: video), 1)
    }

    func testFoundMessagePlurals() {
        XCTAssertEqual(DemoEngine.sample(mixed: true).foundMessage, "Found 3 videos and 4 images.")
        XCTAssertEqual(DemoEngine.sample(mixed: false).foundMessage, "Found 1 video.")
    }
}

@MainActor
final class AppModelTests: XCTestCase {
    func testInvalidURLShowsError() {
        let model = AppModel(engine: DemoEngine())
        model.analyze("http://[bad")
        XCTAssertTrue(model.statusIsError)
        XCTAssertEqual(model.status, "Please paste a valid HTTP or HTTPS URL.")
    }

    func testAnalyzeShowsResults() async throws {
        let model = AppModel(engine: DemoEngine())
        model.analyze("https://www.instagram.com/p/abc/")
        XCTAssertEqual(model.status, "Checking Instagram link…")
        XCTAssertTrue(model.isLoading)
        for _ in 0..<40 where model.isLoading { try await Task.sleep(nanoseconds: 100_000_000) }
        XCTAssertFalse(model.isLoading)
        XCTAssertEqual(model.result?.items.count, 7)
        XCTAssertEqual(model.status, "Found 3 videos and 4 images.")
    }

    func testPasteTriggersAnalyzeOnlyForPastes() {
        let model = AppModel(engine: DemoEngine())
        model.inputChanged(from: "", to: "h")
        XCTAssertFalse(model.isLoading)
        model.inputChanged(from: "", to: "https://youtu.be/abc")
        XCTAssertTrue(model.isLoading)
    }
}

/// Runs the real embedded Python inside the simulator.
final class PythonEngineTests: XCTestCase {
    func testPythonStartsAndImportsEverything() async throws {
        let raw = try await PythonEngine.shared.diagnostics("selftest")
        let json = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(raw.utf8)) as? [String: Any])
        XCTAssertEqual(json["ok"] as? Bool, true, raw)
        let data = try XCTUnwrap(json["data"] as? [String: Any], raw)
        for module in ["yt_dlp", "gallery_dl", "httpx", "requests", "certifi", "yt_dlp_ejs", "ssl", "sqlite3"] {
            let value = String(describing: data[module] ?? "missing")
            XCTAssertFalse(value.hasPrefix("ERROR") || value == "missing", "\(module): \(value)")
        }
        XCTAssertEqual(data["jsc"] as? Bool, true, raw)
        XCTAssertEqual(data["js"] as? String, #"{"sum":42}"#, raw)
        print("Python selftest:", raw)
    }

    func testAnalyzeRejectsPrivateAddresses() async {
        do {
            _ = try await PythonEngine.shared.analyze("http://127.0.0.1/page")
            XCTFail("expected an error")
        } catch {
            XCTAssertEqual(error.localizedDescription,
                           "Use a public HTTP or HTTPS URL. Local and private network addresses are unavailable.")
        }
    }

    func testAnalyzeValidatesEmptyInput() async {
        do {
            _ = try await PythonEngine.shared.analyze("   ")
            XCTFail("expected an error")
        } catch {
            XCTAssertEqual(error.localizedDescription, "Please paste a valid link.")
        }
    }
}
