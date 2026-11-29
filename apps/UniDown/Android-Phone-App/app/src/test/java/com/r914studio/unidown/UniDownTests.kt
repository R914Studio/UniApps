package com.r914studio.unidown

// The same checks as the iPad app's UniDownTests.swift (minus the ones that
// start the real Python, which need a device: see the selftest in MainActivity).

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LinkTextTests {
    @Test fun extractsFirstURLFromSharedText() {
        assertEquals("https://www.tiktok.com/@a/video/1", LinkText.extractURL("Check this out https://www.tiktok.com/@a/video/1 wow"))
    }

    @Test fun addsSchemeWhenMissing() {
        assertEquals("https://youtu.be/abc", LinkText.extractURL("  youtu.be/abc  "))
    }

    @Test fun detectsPlatforms() {
        assertEquals("tiktok", LinkText.detect("https://vm.tiktok.com/ZMabc/"))
        assertEquals("instagram", LinkText.detect("https://www.instagram.com/p/xyz/"))
        assertEquals("facebook", LinkText.detect("https://m.facebook.com/groups/1/permalink/2/?"))
        assertEquals("facebook", LinkText.detect("https://fb.watch/abc"))
        assertEquals("x", LinkText.detect("https://twitter.com/a/status/1"))
        assertEquals("x", LinkText.detect("https://x.com/a/status/1"))
        assertEquals("snapchat", LinkText.detect("https://story.snapchat.com/s/abc"))
        assertEquals("youtube", LinkText.detect("https://youtu.be/abc"))
        assertEquals("pinterest", LinkText.detect("https://www.pinterest.co.uk/pin/1/"))
        assertEquals("pinterest", LinkText.detect("https://pin.it/abc"))
        assertEquals("web", LinkText.detect("https://example.com/gallery"))
    }

    @Test fun rejectsNonHTTP() {
        assertNull(LinkText.detect("http://[bad"))
        assertNull(LinkText.detect("https://"))
        assertNull(LinkText.detect("hello there"))
    }
}

class FormatTests {
    @Test fun duration() {
        assertEquals("3:34", Format.duration(214.0))
        assertEquals("0:05", Format.duration(5.4))
        assertEquals("", Format.duration(null))
    }

    @Test fun bytes() {
        assertEquals("512 B", Format.bytes(512))
        assertEquals("1.5 KB", Format.bytes(1536))
        assertEquals("5.0 MB", Format.bytes(5L * 1024 * 1024))
    }

    @Test fun progressFractionSpansParts() {
        assertEquals(0.25, DownloadProgress(50, 100, 1, 2).fraction!!, 1e-9)
        assertEquals(1.0, DownloadProgress(100, 100, 2, 2).fraction!!, 1e-9)
        assertNull(DownloadProgress(50, 0).fraction)
    }
}

class DecodingTests {
    @Test fun decodesAnalyzePayload() {
        val text = """
        {"token":"t","platform":"instagram","title":"Hello","author":null,"items":[
          {"index":0,"kind":"video","preview":{"url":"https://x/y.jpg","headers":{"User-Agent":"UA"}},
           "width":1080,"height":1920,"duration":12.5,"qualities":[{"id":0,"label":"Best"},{"id":1,"label":"720p"}]},
          {"index":1,"kind":"image","preview":null,"width":null,"height":null,"duration":null,
           "qualities":[{"id":0,"label":"Original"}]}]}
        """
        val r = json.decodeFromString(AnalyzeResult.serializer(), text)
        assertEquals(2, r.items.size)
        assertTrue(r.hasBothKinds)
        assertEquals("1080×1920", r.items[0].dimsLabel())
        assertEquals("Image", r.items[1].dimsLabel())
        assertEquals("UA", r.items[0].preview?.headers?.get("User-Agent"))
        assertEquals("Found 1 video and 1 image.", r.foundMessage)
    }

    @Test fun highestQualityIsDefaultAndLabelsFallBack() {
        val video = MediaItem(0, "video", qualities = listOf(QualityOption(1, "2160p"), QualityOption(2, "1080p")))
        assertEquals(1, video.defaultQuality)
        assertEquals("2160p", video.dimsLabel())
        assertFalse(video.needsSizeProbe)
        val image = MediaItem(1, "image", qualities = listOf(QualityOption(0, "Original")))
        assertTrue(image.needsSizeProbe)
        assertEquals("4032×3024", image.dimsLabel(PixelSize(4032, 3024)))
        val model = AppModel(FakeEngine(), CoroutineScope(Dispatchers.Unconfined))
        assertEquals(1, model.quality(video))
    }

    @Test fun foundMessagePlurals() {
        assertEquals("Found 3 videos and 4 images.", FakeEngine.sample.foundMessage)
    }
}

class AppModelTests {
    @Test fun invalidURLShowsError() {
        val model = AppModel(FakeEngine(), CoroutineScope(Dispatchers.Unconfined))
        model.analyze("http://[bad")
        assertTrue(model.statusIsError)
        assertEquals("Please paste a valid HTTP or HTTPS URL.", model.status)
    }

    @Test fun analyzeShowsResults() {
        val engine = FakeEngine()
        val model = AppModel(engine, CoroutineScope(Dispatchers.Unconfined))
        model.analyze("https://www.instagram.com/p/abc/")
        assertEquals("Checking Instagram link…", model.status)
        assertTrue(model.isLoading)
        engine.answer.complete(FakeEngine.sample)
        assertFalse(model.isLoading)
        assertEquals(7, model.result?.items?.size)
        assertEquals("Found 3 videos and 4 images.", model.status)
    }

    @Test fun pasteTriggersAnalyzeOnlyForPastes() {
        val model = AppModel(FakeEngine(), CoroutineScope(Dispatchers.Unconfined))
        model.inputChanged("", "h")
        assertFalse(model.isLoading)
        model.inputChanged("", "https://youtu.be/abc")
        assertTrue(model.isLoading)
    }
}

/** Answers analyze when the test says so; like the iPad's DemoEngine sample (3 videos, 4 images). */
class FakeEngine : MediaEngine {
    val answer = CompletableDeferred<AnalyzeResult>()
    override suspend fun analyze(url: String) = answer.await()
    override suspend fun download(token: String, item: MediaItem, quality: Int, progress: (DownloadProgress) -> Unit): DownloadedFile =
        throw EngineError("not in tests")

    companion object {
        val sample = AnalyzeResult(
            token = "demo", platform = "instagram", title = "Demo", author = "unidown",
            items = (0 until 7).map { i ->
                MediaItem(i, if (i < 3) "video" else "image", qualities = listOf(QualityOption(0, "Best")))
            },
        )
    }
}
