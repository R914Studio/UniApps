package com.r914studio.unitv

// The same checks as the iPad app's DataTests.swift (and the Windows app's Rust tests).

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream

class DataTests {
    @Test fun channelNamesAreCleaned() {
        assertEquals("MBC 1", channelTitle("AR: MBC 1 ᴴᴰ").first)
        assertEquals("HD", channelTitle("AR: MBC 1 ᴴᴰ").second)
        assertEquals("THAMANYA 1 SPORT", channelTitle("F: THAMANYA 1 SPORT HD").first)
        assertEquals("HD", channelTitle("F: THAMANYA 1 SPORT HD").second)
        assertEquals("RAW", channelTitle("AR: MBC 1 ᴿᴬᵂ").second)
        assertEquals("Al Jazeera", channelTitle("Al Jazeera").first)
        assertEquals("", channelTitle("Al Jazeera").second)
        assertEquals("###### RELAX ######", channelTitle("###### RELAX ᴿᴬᵂ ######").first)
    }

    @Test fun movieNamesAreSplit() {
        val (prefix, rest) = splitPrefix("4K-TR: Ajan Salt (2010)")
        assertEquals("4K-TR", prefix)
        assertEquals("Ajan Salt", splitYear(rest).first)
        assertEquals("2010", splitYear(rest).second)
        assertEquals("", splitPrefix("Mission: Impossible").first)
        assertEquals("Mission: Impossible", splitPrefix("Mission: Impossible").second)
    }

    @Test fun episodeTitles() {
        assertEquals("Frightened Corpse", episodeTitle("KU: Kabaneri (2016) - S01E01 - Frightened Corpse", 1))
        assertEquals("Episode 3", episodeTitle("Show - S02E03", 3))
        assertEquals("Episode 4", episodeTitle("", 4))
    }

    @Test fun thousands() {
        assertEquals("31,174", group(31174))
        assertEquals("999", group(999))
    }

    @Test fun serverAddresses() {
        assertEquals("http://example.com:8080", normalizeServer("example.com:8080/"))
        assertEquals("http://host", normalizeServer("http://host/get.php?username=a"))
        assertEquals("https://host", normalizeServer("https://host/"))
        val creds = Creds.of("host:80", "u", "p")
        assertEquals("http://host:80/live/u/p/7.ts", creds.liveURL("7", "ts"))
        assertEquals("http://host:80/movie/u/p/9.mp4", creds.movieURL("9", ""))
        assertEquals("http://host:80/timeshift/u/p/60/2026-11-18:01-00/7.ts", creds.catchupURL("7", "2026-11-18:01-00", 60))
    }

    @Test fun guideTimes() {
        assertEquals(0L, xmltvTime("19700101000000 +0000"))
        assertEquals(0L, xmltvTime("19700101010000 +0100"))
        // The server said 2026-11-19 00:36:35 (+0100) was 1795044995.
        assertEquals(1_795_044_995L, xmltvTime("20261119003635 +0100"))
        assertEquals("2026-11-18:01-00", serverTime("20261118010000 +0100"))
    }

    @Test fun guideParsesProgrammes() {
        val xml = """<?xml version="1.0"?><tv><channel id="A.ae"><display-name>A</display-name></channel>
<programme start="20300101100000 +0000" stop="20300101110000 +0000" channel="A.ae"><title>News &amp; more</title><desc>D</desc></programme>
<programme start="20300101090000 +0000" stop="20300101100000 +0000" channel="A.ae"><title>Early</title></programme></tv>"""
        val guide = parseXMLTV(ByteArrayInputStream(xml.toByteArray()), 0)
        val list = guide.programmes("a.AE")
        assertEquals(2, list.size)
        assertEquals("Early", list.first().title)
        assertEquals("News & more", list.last().title)
        assertEquals("D", list.last().desc)
        assertEquals(60, list.first().minutes)
    }

    @Test fun seriesInfo() {
        val json = JSONObject(
            """{"episodes":{"2":[{"id":"21","episode_num":1,"title":"Show - S02E01 - Back"}],
               "1":[{"id":"12","episode_num":2,"title":"Two"},{"id":"11","episode_num":1,"title":"One"}]}}"""
        )
        val info = parseSeriesInfo(json)
        assertEquals(listOf(1, 2), info.seasons.map { it.first })
        assertEquals("11", info.first()?.id)
        assertEquals("21", info.next("12")?.id)
        assertEquals("12", info.before("21")?.id)
        assertNull(info.before("11"))
        assertEquals("Back", info.episode("21")?.title)
        assertEquals(2, info.episode("21")?.season)
    }

    @Test fun progress() {
        assertTrue(WatchProgress(600.0, 1000.0, 0, "x").resumable)
        assertFalse(WatchProgress(950.0, 1000.0, 0, "x").resumable)
        assertTrue(WatchProgress(950.0, 1000.0, 0, "x").finished)
        assertFalse(WatchProgress(30.0, 1000.0, 0, "x").resumable)
    }

    @Test fun settingsReadTheWindowsFormat() {
        val text = """{"server":"h","username":"u","password":"p","stream_format":"m3u8","channels":[{"name":"A","stream_id":"5","custom_url":""}],"pip_on_top":true}"""
        val s = Settings.decode(text)
        assertEquals("5", s.channels.first().streamID)
        assertEquals("m3u8", s.streamFormat)
        assertEquals("http://h/live/u/p/5.m3u8", s.streamURL(s.channels[0]))
    }

    @Test fun pictureReadsTheWindowsSettings() {
        val text = """{"server":"h","username":"u","picture":{"ai_upscale":false,"rtx_hdr":true,"smooth_motion":true,"sharpness":30,"gamma":-5}}"""
        val s = Settings.decode(text)
        assertTrue(s.picture.smoothMotion)
        assertTrue(s.picture.deband)
        assertEquals(30.0, s.picture.sharpness, 0.0)
        assertEquals(-5.0, s.picture.gamma, 0.0)
        assertEquals(Picture(), Settings().picture)
    }

    @Test fun pictureProperties() {
        val props = Picture(brightness = 10.0, sharpness = 50.0, hqScaling = false).mpvProps().toMap()
        assertEquals("10", props["brightness"])
        assertEquals("sharpness=0.50", props["glsl-shader-opts"])
        assertEquals("lanczos", props["scale"])
        assertEquals("audio", props["video-sync"])
        assertEquals("yes", Picture().mpvProps().toMap()["deband"])
    }

    @Test fun resolutionLabels() {
        assertEquals("1080p", resolutionLabel(1920, 1080))
        assertEquals("1080p", resolutionLabel(1920, 800))
        assertEquals("720p", resolutionLabel(1280, 720))
        assertEquals("576p", resolutionLabel(720, 576))
        assertEquals("4K", resolutionLabel(3840, 2160))
        assertEquals("360p", resolutionLabel(640, 360))
        assertNull(resolutionLabel(0, 0))
    }
}

class BannerTests {
    private val now = 2_000_000_000L

    @org.junit.Test
    fun pickedFirstAndNewestFillIn() {
        // 0..7 long ago, 8 and 9 this week.
        val times = (0 until 10).map { now - 400 * 86400L + it * 86400L }.toMutableList()
        times[8] = now - 3600
        times[9] = now - 7200
        val items = bannerIndexes(null, times, now)
        org.junit.Assert.assertEquals(5, items.size)
        org.junit.Assert.assertEquals(listOf(8, 9), items.take(2))
        val picked = bannerIndexes(2, times, now)
        org.junit.Assert.assertEquals(2, picked[0])
        org.junit.Assert.assertEquals(1, picked.count { it == 2 })
    }

    @org.junit.Test
    fun manyNewShowsTen() {
        val times = (0 until 30).map { now - it * 60L }
        org.junit.Assert.assertEquals((0 until 10).toList(), bannerIndexes(null, times, now))
    }

    @org.junit.Test
    fun empty() {
        org.junit.Assert.assertTrue(bannerIndexes(null, emptyList(), now).isEmpty())
    }
}

class ContinueSeriesTests {
    private fun prog(pos: Double, at: Long) = WatchProgress(pos, 2400.0, at, "Show · S1 E1")

    @org.junit.Test
    fun unfinishedNewestFirst() {
        var lib = Library(
            progress = mapOf(episodeKey("1") to prog(600.0, 10), episodeKey("2") to prog(900.0, 20), episodeKey("3") to prog(2400.0, 30)),
            lastEpisode = mapOf("a" to "1", "b" to "2", "c" to "3"),
        )
        org.junit.Assert.assertEquals(listOf("b", "a"), lib.continueSeries().map { it.first })
        lib = lib.copy(lastEpisode = lib.lastEpisode - "b")
        org.junit.Assert.assertEquals(listOf("a"), lib.continueSeries().map { it.first })
    }
}
