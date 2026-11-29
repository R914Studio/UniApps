package com.r914studio.unidown

// Joins yt-dlp's separate video and audio streams without re-encoding, as
// ffmpeg does on the PC and AVFoundation on the iPad (MediaMerger.swift).
// MP4 for H.264/HEVC/AV1 with AAC; WebM for VP8/VP9 with Opus/Vorbis. The
// Android gallery plays both, so no conversion step is needed.

import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMuxer
import java.io.File
import java.nio.ByteBuffer

object MediaMerger {
    private val webmCodecs = setOf("video/x-vnd.on2.vp8", "video/x-vnd.on2.vp9", "audio/opus", "audio/vorbis")

    /** Returns the merged file (merged.mp4 or merged.webm) in [dir]. */
    fun merge(video: File, audio: File, dir: File): File {
        val inputs = listOf(video to "video/", audio to "audio/")
        val tracks = inputs.map { (file, prefix) ->
            val ex = MediaExtractor().apply { setDataSource(file.path) }
            val index = (0 until ex.trackCount).firstOrNull {
                ex.getTrackFormat(it).getString(MediaFormat.KEY_MIME)?.startsWith(prefix) == true
            } ?: throw IllegalArgumentException("no $prefix track in ${file.name}")
            ex.selectTrack(index)
            ex to ex.getTrackFormat(index)
        }
        try {
            val mimes = tracks.map { it.second.getString(MediaFormat.KEY_MIME) ?: "" }
            val webm = mimes.all { it in webmCodecs }
            val out = File(dir, if (webm) "merged.webm" else "merged.mp4")
            val muxer = MediaMuxer(
                out.path,
                if (webm) MediaMuxer.OutputFormat.MUXER_OUTPUT_WEBM else MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4,
            )
            try {
                val outTracks = tracks.map { muxer.addTrack(it.second) }
                muxer.start()
                val buffer = ByteBuffer.allocate(4 * 1024 * 1024)
                val info = MediaCodec.BufferInfo()
                tracks.forEachIndexed { i, (ex, _) ->
                    while (true) {
                        val size = ex.readSampleData(buffer, 0)
                        if (size < 0) break
                        info.set(0, size, ex.sampleTime, if (ex.sampleFlags and MediaExtractor.SAMPLE_FLAG_SYNC != 0) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0)
                        muxer.writeSampleData(outTracks[i], buffer, info)
                        ex.advance()
                    }
                }
                muxer.stop()
            } finally {
                muxer.release()
            }
            return out
        } finally {
            tracks.forEach { it.first.release() }
        }
    }
}
