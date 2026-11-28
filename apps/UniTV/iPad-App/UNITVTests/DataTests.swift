import XCTest
@testable import UNITV

/// The same checks as the Windows app's Rust tests, plus a few for the
/// parts that are new in Swift.
final class DataTests: XCTestCase {
    func testChannelNamesAreCleaned() {
        XCTAssertEqual(channelTitle("AR: MBC 1 ᴴᴰ").0, "MBC 1")
        XCTAssertEqual(channelTitle("AR: MBC 1 ᴴᴰ").1, "HD")
        XCTAssertEqual(channelTitle("F: THAMANYA 1 SPORT HD").0, "THAMANYA 1 SPORT")
        XCTAssertEqual(channelTitle("F: THAMANYA 1 SPORT HD").1, "HD")
        XCTAssertEqual(channelTitle("AR: MBC 1 ᴿᴬᵂ").1, "RAW")
        XCTAssertEqual(channelTitle("Al Jazeera").0, "Al Jazeera")
        XCTAssertEqual(channelTitle("Al Jazeera").1, "")
        XCTAssertEqual(channelTitle("###### RELAX ᴿᴬᵂ ######").0, "###### RELAX ######")
    }

    func testMovieNamesAreSplit() {
        let (prefix, rest) = splitPrefix("4K-TR: Ajan Salt (2010)")
        XCTAssertEqual(prefix, "4K-TR")
        XCTAssertEqual(splitYear(rest).0, "Ajan Salt")
        XCTAssertEqual(splitYear(rest).1, "2010")
        XCTAssertEqual(splitPrefix("Mission: Impossible").0, "")
        XCTAssertEqual(splitPrefix("Mission: Impossible").1, "Mission: Impossible")
    }

    func testEpisodeTitles() {
        XCTAssertEqual(episodeTitle("KU: Kabaneri (2016) - S01E01 - Frightened Corpse", num: 1), "Frightened Corpse")
        XCTAssertEqual(episodeTitle("Show - S02E03", num: 3), "Episode 3")
        XCTAssertEqual(episodeTitle("", num: 4), "Episode 4")
    }

    func testThousands() {
        XCTAssertEqual(group(31174), "31,174")
        XCTAssertEqual(group(999), "999")
    }

    func testServerAddresses() {
        XCTAssertEqual(normalizeServer("example.com:8080/"), "http://example.com:8080")
        XCTAssertEqual(normalizeServer("http://host/get.php?username=a"), "http://host")
        XCTAssertEqual(normalizeServer("https://host/"), "https://host")
        let creds = Creds(server: "host:80", user: "u", pass: "p")
        XCTAssertEqual(creds.liveURL("7", format: "ts"), "http://host:80/live/u/p/7.ts")
        XCTAssertEqual(creds.movieURL("9", ext: ""), "http://host:80/movie/u/p/9.mp4")
        XCTAssertEqual(creds.catchupURL("7", start: "2026-11-18:01-00", minutes: 60), "http://host:80/timeshift/u/p/60/2026-11-18:01-00/7.ts")
    }

    func testGuideTimes() {
        XCTAssertEqual(xmltvTime("19700101000000 +0000"), 0)
        XCTAssertEqual(xmltvTime("19700101010000 +0100"), 0)
        // The server said 2026-11-19 00:36:35 (+0100) was 1795044995.
        XCTAssertEqual(xmltvTime("20261119003635 +0100"), 1_795_044_995)
        XCTAssertEqual(serverTime("20261118010000 +0100"), "2026-11-18:01-00")
    }

    func testGuideParsesProgrammes() {
        let xml = """
        <?xml version="1.0"?><tv><channel id="A.ae"><display-name>A</display-name></channel>
        <programme start="20300101100000 +0000" stop="20300101110000 +0000" channel="A.ae"><title>News &amp; more</title><desc>D</desc></programme>
        <programme start="20300101090000 +0000" stop="20300101100000 +0000" channel="A.ae"><title>Early</title></programme></tv>
        """
        let guide = parseXMLTV(Data(xml.utf8), now: 0)
        let list = guide.programmes("a.AE")
        XCTAssertEqual(list.count, 2)
        XCTAssertEqual(list.first?.title, "Early")
        XCTAssertEqual(list.last?.title, "News & more")
        XCTAssertEqual(list.last?.desc, "D")
        XCTAssertEqual(list.first?.minutes, 60)
    }

    func testSeriesInfo() {
        let json: [String: Any] = ["episodes": [
            "2": [["id": "21", "episode_num": 1, "title": "Show - S02E01 - Back"]],
            "1": [["id": "12", "episode_num": 2, "title": "Two"], ["id": "11", "episode_num": 1, "title": "One"]],
        ]]
        let info = parseSeriesInfo(json)
        XCTAssertEqual(info.seasons.map(\.0), [1, 2])
        XCTAssertEqual(info.first()?.id, "11")
        XCTAssertEqual(info.next(after: "12")?.id, "21")
        XCTAssertEqual(info.before("21")?.id, "12")
        XCTAssertNil(info.before("11"))
        XCTAssertEqual(info.episode("21")?.title, "Back")
        XCTAssertEqual(info.episode("21")?.season, 2)
    }

    func testProgress() {
        let p = WatchProgress(pos: 600, dur: 1000, at: 0, title: "x")
        XCTAssertTrue(p.resumable)
        XCTAssertFalse(WatchProgress(pos: 950, dur: 1000, at: 0, title: "x").resumable)
        XCTAssertTrue(WatchProgress(pos: 950, dur: 1000, at: 0, title: "x").finished)
        XCTAssertFalse(WatchProgress(pos: 30, dur: 1000, at: 0, title: "x").resumable)
    }

    func testPictureFilters() throws {
        var p = Picture()
        // Recommended: deinterlace and deband only.
        XCTAssertEqual(p.mpvFilters, "@udeint:lavfi-bwdif=mode=send_field:deint=interlaced,@udeband:lavfi-gradfun=strength=1.2:radius=16")
        p.deinterlace = false
        p.deband = false
        XCTAssertEqual(p.mpvFilters, "")
        p.brightness = 10
        p.sharpness = 50
        XCTAssertEqual(p.mpvFilters, "@ueq:lavfi-eq=brightness=0.100:contrast=1.000:saturation=1.000:gamma=1.000,@ucas:lavfi-cas=strength=0.500")
        // Moving a slider that's already off 0 keeps the same filters (changed live).
        var q = p
        q.brightness = 20
        XCTAssertTrue(q.sameFilters(as: p))
        q.sharpness = 0
        XCTAssertFalse(q.sameFilters(as: p))
    }

    func testPictureReadsTheWindowsSettings() throws {
        let json = #"{"server":"h","username":"u","picture":{"ai_upscale":false,"rtx_hdr":true,"smooth_motion":true,"sharpness":30,"gamma":-5}}"#
        let s = try JSONDecoder().decode(Settings.self, from: Data(json.utf8))
        XCTAssertFalse(s.picture.aiUpscale)
        XCTAssertTrue(s.picture.deband)
        XCTAssertEqual(s.picture.sharpness, 30)
        XCTAssertEqual(s.picture.gamma, -5)
        XCTAssertEqual(Settings().picture, Picture())
    }

    func testResolutionLabels() {
        XCTAssertEqual(resolutionLabel(width: 1920, height: 1080), "1080p")
        XCTAssertEqual(resolutionLabel(width: 1920, height: 800), "1080p")
        XCTAssertEqual(resolutionLabel(width: 1280, height: 720), "720p")
        XCTAssertEqual(resolutionLabel(width: 720, height: 576), "576p")
        XCTAssertEqual(resolutionLabel(width: 3840, height: 2160), "4K")
        XCTAssertEqual(resolutionLabel(width: 640, height: 360), "360p")
        XCTAssertNil(resolutionLabel(width: 0, height: 0))
    }

    func testSettingsReadTheWindowsFormat() throws {
        let json = #"{"server":"h","username":"u","password":"p","stream_format":"m3u8","channels":[{"name":"A","stream_id":"5","custom_url":""}],"pip_on_top":true}"#
        let s = try JSONDecoder().decode(Settings.self, from: Data(json.utf8))
        XCTAssertEqual(s.channels.first?.streamID, "5")
        XCTAssertEqual(s.streamFormat, "m3u8")
        XCTAssertEqual(s.streamURL(s.channels[0]), "http://h/live/u/p/5.m3u8")
    }
}
