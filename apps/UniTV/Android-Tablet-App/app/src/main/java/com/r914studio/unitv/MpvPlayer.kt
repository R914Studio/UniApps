package com.r914studio.unitv

// Video player: libmpv drawing with the graphics chip into a TextureView.
// One player for the whole app; its view moves to wherever the video is
// shown (see PlayerSurface). Port of the iPad app's MPVPlayer.swift.

import android.content.Context
import android.graphics.SurfaceTexture
import android.os.Handler
import android.os.Looper
import android.view.Surface
import android.view.TextureView
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.jdtech.mpv.MPVLib
import java.io.File
import kotlin.math.roundToInt

/** Where playback is. Live: what the timeshift buffer holds, in stream timestamps. Movies and episodes: 0 to the duration. */
data class Timeline(
    val pos: Double,
    /** Oldest buffered moment (0 for movies). */
    val start: Double,
    /** Newest buffered moment (live), or the duration. */
    val end: Double,
    val paused: Boolean,
)

/** How to play a stream. */
data class PlayOpts(
    val volume: Double,
    val muted: Boolean,
    /** Live: seconds kept for rewinding (0 = off). */
    val timeshiftSecs: Double,
    /** A movie, episode or recording: it has a length and ends. */
    val vod: Boolean,
    /** Start this many seconds in (resuming). */
    val startSecs: Double,
)

/** How a stream ended by itself. */
sealed class PlayerExit {
    /** Played to the end. */
    data object Ended : PlayerExit()
    /** Couldn't be opened at all. */
    data class Failed(val message: String) : PlayerExit()
    /** Dropped while playing. */
    data object Dropped : PlayerExit()
}

class MpvPlayer(private val context: Context) : MPVLib.EventObserver {
    var timeline by mutableStateOf<Timeline?>(null)
        private set
    /** A stream is loaded (playing, paused or still opening). */
    var isPlaying by mutableStateOf(false)
        private set
    var isVod by mutableStateOf(false)
        private set
    /** Waiting for the network. */
    var buffering by mutableStateOf(false)
        private set
    /** The picture's own size ("1080p · 50 fps"), once known. */
    var videoInfo by mutableStateOf<String?>(null)
        private set
    var onExit: ((PlayerExit) -> Unit)? = null

    /** The one video view; PlayerSurface moves it to where the video shows. */
    val view: TextureView = TextureView(context)
    private val main = Handler(Looper.getMainLooper())
    private var mpv: MPVLib? = null
    private var surface: Surface? = null
    private var timeshiftSecs = 0.0
    /** First timestamp of the current live stream (start of the buffer). */
    private var firstPos: Double? = null
    private var pos: Double? = null
    private var duration: Double? = null
    private var cacheEnd: Double? = null
    private var paused = false
    private var opened = false
    private var sourceWidth = 0
    private var sourceHeight = 0
    private var fps = 0.0

    init {
        setUp()
        view.surfaceTextureListener = object : TextureView.SurfaceTextureListener {
            override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) = attach(st, w, h)
            override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) {
                mpv?.setPropertyString("android-surface-size", "${w}x$h")
            }
            override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
                detach()
                return true
            }
            override fun onSurfaceTextureUpdated(st: SurfaceTexture) {}
        }
    }

    private fun setUp() {
        val m = try {
            MPVLib.create(context)
        } catch (e: Throwable) {
            null
        } ?: return
        // The sharpening shader (Picture settings), as in the Windows app.
        val shader = File(context.filesDir, "sharpen.glsl")
        runCatching { context.resources.openRawResource(R.raw.sharpen).use { inp -> shader.outputStream().use { inp.copyTo(it) } } }
        // No picture until a view is there (see attach): the GPU renderer starts with the view.
        m.setOptionString("vo", "null")
        m.setOptionString("gpu-context", "android")
        m.setOptionString("opengl-es", "yes")
        // The hardware decoder; frames come back so the picture settings can work on them.
        m.setOptionString("hwdec", "mediacodec-copy")
        m.setOptionString("hwdec-codecs", "h264,hevc,mpeg4,mpeg2video,vp8,vp9,av1")
        m.setOptionString("ao", "audiotrack,opensles")
        m.setOptionString("keep-open", "no")
        m.setOptionString("idle", "yes")
        m.setOptionString("force-window", "no")
        m.setOptionString("cache", "yes")
        m.setOptionString("demuxer-seekable-cache", "yes")
        m.setOptionString("network-timeout", "20")
        m.setOptionString("user-agent", USER_AGENT)
        m.setOptionString("subs-match-os-language", "yes")
        m.setOptionString("subs-fallback", "yes")
        // This mpv has no list of trusted certificates: https streams (some
        // providers, custom streams) would all fail the check. As on the iPad.
        m.setOptionString("tls-verify", "no")
        // No youtube-dl on Android; don't try it when a stream fails.
        m.setOptionString("ytdl", "no")
        if (shader.exists()) m.setOptionString("glsl-shaders", shader.absolutePath)
        m.init()
        m.addObserver(this)
        for ((name, format) in listOf(
            "time-pos" to MPVLib.MpvFormat.MPV_FORMAT_DOUBLE, "duration" to MPVLib.MpvFormat.MPV_FORMAT_DOUBLE,
            "demuxer-cache-time" to MPVLib.MpvFormat.MPV_FORMAT_DOUBLE, "pause" to MPVLib.MpvFormat.MPV_FORMAT_FLAG,
            "paused-for-cache" to MPVLib.MpvFormat.MPV_FORMAT_FLAG, "video-params/w" to MPVLib.MpvFormat.MPV_FORMAT_INT64,
            "video-params/h" to MPVLib.MpvFormat.MPV_FORMAT_INT64, "container-fps" to MPVLib.MpvFormat.MPV_FORMAT_DOUBLE,
        )) m.observeProperty(name, format)
        mpv = m
    }

    private fun attach(st: SurfaceTexture, w: Int, h: Int) {
        val m = mpv ?: return
        val s = Surface(st)
        surface = s
        m.attachSurface(s)
        m.setOptionString("force-window", "yes")
        m.setPropertyString("android-surface-size", "${w}x$h")
        m.setPropertyString("vo", "gpu")
    }

    private fun detach() {
        val m = mpv ?: return
        // Keeps playing (sound, timeshift) without a picture until a view is back.
        m.setPropertyString("vo", "null")
        m.setOptionString("force-window", "no")
        m.detachSurface()
        surface?.release()
        surface = null
    }

    /** Timeshift window of the current stream in seconds (0 when off). */
    val timeshiftWindow: Double get() = timeshiftSecs

    fun play(url: String, title: String, opts: PlayOpts) {
        val m = mpv ?: run {
            onExit?.invoke(PlayerExit.Failed("The video player could not start."))
            return
        }
        firstPos = null
        pos = null
        duration = null
        cacheEnd = null
        paused = false
        opened = false
        timeline = null
        videoInfo = null
        sourceWidth = 0
        sourceHeight = 0
        fps = 0.0
        isVod = opts.vod
        timeshiftSecs = if (opts.vod) 0.0 else opts.timeshiftSecs
        m.setPropertyString("volume", opts.volume.roundToInt().toString())
        m.setPropertyString("mute", if (opts.muted) "yes" else "no")
        m.setPropertyString("force-media-title", title)
        // Live: keep the last minutes in memory so they can be rewound.
        val backBytes = if (opts.vod) 50L * 1024 * 1024 else (maxOf(opts.timeshiftSecs, 60.0) * 1_000_000).toLong()
        m.setPropertyString("demuxer-max-back-bytes", backBytes.toString())
        m.setPropertyString("demuxer-max-bytes", (150L * 1024 * 1024).toString())
        m.setPropertyString("pause", "no")
        m.setPropertyString("start", if (opts.vod && opts.startSecs > 1) "+${opts.startSecs.toInt()}" else "none")
        m.command(arrayOf("loadfile", url, "replace"))
        isPlaying = true
    }

    /** Seconds forward (or back, negative) from where playback is. */
    fun skip(secs: Double) {
        val tl = timeline ?: return
        val last = if (isVod) tl.end - 2 else tl.end - 1
        seek((tl.pos + secs).coerceIn(tl.start, maxOf(last, tl.start)))
    }

    fun stop() {
        mpv?.command(arrayOf("stop"))
        isPlaying = false
        timeline = null
        buffering = false
        videoInfo = null
    }

    fun setPaused(on: Boolean) {
        mpv?.setPropertyString("pause", if (on) "yes" else "no")
        paused = on
        publish()
    }

    fun setVolume(volume: Double) = mpv?.setPropertyString("volume", volume.roundToInt().toString())
    fun setMuted(muted: Boolean) = mpv?.setPropertyString("mute", if (muted) "yes" else "no")

    /** Jump to an absolute stream timestamp (inside the timeshift buffer, or seconds into a movie). */
    fun seek(t: Double) {
        mpv?.command(arrayOf("seek", String.format(java.util.Locale.US, "%.3f", t), "absolute"))
        pos = t
        publish()
    }

    /** Applies picture settings, at once if something is playing. */
    fun setPicture(p: Picture) {
        val m = mpv ?: return
        for ((name, value) in p.mpvProps()) m.setPropertyString(name, value)
    }

    // MARK: Events (they come on mpv's thread; handled on the main thread)

    override fun eventProperty(property: String) {
        if (property == "time-pos") main.post {
            pos = null
            publish()
        }
    }

    override fun eventProperty(property: String, value: Long) {
        main.post {
            when (property) {
                "video-params/w" -> sourceWidth = value.toInt()
                "video-params/h" -> sourceHeight = value.toInt()
            }
            updateVideoInfo()
        }
    }

    override fun eventProperty(property: String, value: Double) {
        main.post {
            when (property) {
                "time-pos" -> {
                    pos = value
                    if (firstPos == null) firstPos = value
                }
                "duration" -> duration = value
                "demuxer-cache-time" -> cacheEnd = value
                "container-fps" -> {
                    fps = value
                    updateVideoInfo()
                }
            }
            publish()
        }
    }

    override fun eventProperty(property: String, value: Boolean) {
        main.post {
            when (property) {
                "pause" -> paused = value
                "paused-for-cache" -> buffering = value
            }
            publish()
            onPauseChanged?.invoke()
        }
    }

    /** Called when pause changes (picture-in-picture buttons follow it). */
    var onPauseChanged: (() -> Unit)? = null

    override fun event(eventId: Int) {
        if (eventId == MPVLib.MpvEvent.MPV_EVENT_FILE_LOADED) main.post { opened = true }
    }

    override fun eventEndFile(reason: Int, error: Int) {
        main.post {
            // Replaced by the next file, or stopped by us: not an exit.
            if (reason == MPVLib.MpvEndFileReason.MPV_END_FILE_REASON_STOP ||
                reason == MPVLib.MpvEndFileReason.MPV_END_FILE_REASON_REDIRECT
            ) return@post
            if (!isPlaying) return@post
            isPlaying = false
            timeline = null
            videoInfo = null
            val exit = when {
                reason == MPVLib.MpvEndFileReason.MPV_END_FILE_REASON_EOF -> if (isVod) PlayerExit.Ended else PlayerExit.Dropped
                !opened -> PlayerExit.Failed("Could not play this stream (offline, wrong ID, or try switching TS/M3U8 in Settings).")
                else -> PlayerExit.Dropped
            }
            onExit?.invoke(exit)
        }
    }

    private fun updateVideoInfo() {
        if (!isPlaying) return
        val res = resolutionLabel(sourceWidth, sourceHeight) ?: return
        val info = if (fps > 1) "$res · ${fps.roundToInt()} fps" else res
        if (info != videoInfo) videoInfo = info
    }

    private fun publish() {
        val p = pos
        if (!isPlaying || p == null) {
            if (timeline != null) timeline = null
            return
        }
        val new = when {
            isVod -> duration?.let { Timeline(p.coerceIn(0.0, it), 0.0, it, paused) }
            timeshiftSecs > 0 -> {
                val end = maxOf(cacheEnd ?: p, p)
                val start = maxOf(minOf(firstPos ?: p, p), end - timeshiftSecs)
                Timeline(p, start, end, paused)
            }
            else -> null
        }
        if (new != timeline) timeline = new
    }

    // MARK: Where the video shows

    private val hosts = mutableListOf<Pair<FrameLayout, Boolean>>()

    /** A place for the video; `fullscreen` ones take it while full screen (or picture-in-picture) is on. */
    fun addHost(host: FrameLayout, fullscreen: Boolean) {
        hosts.add(host to fullscreen)
    }

    fun removeHost(host: FrameLayout) {
        hosts.removeAll { it.first === host }
        if (view.parent === host) host.removeView(view)
    }

    /** Puts the video in the last place shown that fits the screen's state. */
    fun route(fullscreen: Boolean) {
        val target = hosts.lastOrNull { it.second == fullscreen }?.first ?: return
        if (view.parent === target) return
        (view.parent as? ViewGroup)?.removeView(view)
        target.addView(view, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    }
}
