package com.r914studio.unidown

// The real engine: UniDown's Python extractors running inside the app
// (Chaquopy). Port of the iPad app's PythonEngine.swift; the Python side is
// the very same unidown_bridge.py.

import android.content.Context
import com.chaquo.python.PyObject
import com.chaquo.python.Python
import com.chaquo.python.android.AndroidPlatform
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import java.util.UUID
import kotlin.concurrent.thread

val json = Json { ignoreUnknownKeys = true; explicitNulls = false }

/** Starts Python once per process, off the main thread. */
object PythonRuntime {
    private val ready = CompletableDeferred<PyObject>()
    @Volatile private var started = false

    fun start(context: Context) {
        if (started) return
        started = true
        val app = context.applicationContext
        thread(name = "python-start") {
            try {
                if (!Python.isStarted()) Python.start(AndroidPlatform(app))
                ready.complete(Python.getInstance().getModule("unidown_bridge"))
            } catch (e: Throwable) {
                ready.completeExceptionally(EngineError("Python failed to start: ${e.message}"))
            }
        }
    }

    suspend fun bridge(): PyObject = ready.await()

    /** Calls `unidown_bridge.<function>(argument)` and returns the raw JSON string (blocking). */
    suspend fun call(function: String, argument: String): String {
        val bridge = bridge()
        return withContext(Dispatchers.IO) { bridge.callAttr(function, argument).toString() }
    }
}

class PythonEngine : MediaEngine {
    private fun arg(vararg pairs: Pair<String, Any>): String = JsonObject(pairs.associate { (k, v) ->
        k to when (v) {
            is Number -> JsonPrimitive(v)
            else -> JsonPrimitive(v.toString())
        }
    }).toString()

    /** Unwraps {"ok": true, "data": …} or throws the user-facing error. */
    private suspend fun <T> call(function: String, argument: String, serializer: KSerializer<T>): T {
        val raw = PythonRuntime.call(function, argument)
        val envelope = try { json.parseToJsonElement(raw) as JsonObject } catch (_: Exception) {
            throw EngineError("Something went wrong while reading that link.")
        }
        val ok = (envelope["ok"] as? JsonPrimitive)?.booleanOrNull == true
        val data: JsonElement? = envelope["data"]
        if (!ok || data == null) {
            throw EngineError((envelope["error"] as? JsonPrimitive)?.contentOrNull ?: "Something went wrong while reading that link.")
        }
        return try { json.decodeFromJsonElement(serializer, data) } catch (_: Exception) {
            throw EngineError("Something went wrong while reading that link.")
        }
    }

    override suspend fun analyze(url: String): AnalyzeResult =
        call("analyze", arg("url" to url), AnalyzeResult.serializer())

    /** At most three header reads at once (each one blocks on the network inside Python). */
    private val probes = Semaphore(3)

    override suspend fun imageSize(token: String, index: Int): PixelSize? = probes.withPermit {
        try {
            call("image_size", arg("token" to token, "index" to index), PixelSize.serializer())
                .takeIf { it.width > 0 && it.height > 0 }
        } catch (_: Exception) {
            null
        }
    }

    /** Raw JSON from a diagnostics function (selftest / logs). */
    suspend fun diagnostics(function: String): String = PythonRuntime.call(function, "")

    @Serializable private data class JobStart(val job: String)
    @Serializable private data class JobFile(val path: String, val role: String, val kind: String)
    @Serializable private data class JobStatus(
        val state: String, val got: Long, val total: Long, val part: Int, val parts: Int,
        val files: List<JobFile>, val name: String, val error: String,
    )

    override suspend fun download(
        token: String, item: MediaItem, quality: Int,
        progress: (DownloadProgress) -> Unit,
    ): DownloadedFile {
        val workdir = File(App.instance.cacheDir, "unidown_${UUID.randomUUID()}").apply { mkdirs() }
        val job = call(
            "start_download",
            arg("token" to token, "index" to item.index, "q" to quality, "dir" to workdir.path),
            JobStart.serializer(),
        ).job

        var status: JobStatus
        while (true) {
            status = call("job_status", job, JobStatus.serializer())
            if (status.state != "running") break
            progress(DownloadProgress(status.got, status.total, status.part, status.parts))
            delay(250)
        }
        if (status.state != "done" || status.files.isEmpty()) {
            throw EngineError(status.error.ifEmpty { "Download failed" })
        }

        val name = status.name.ifEmpty { "UniDown_media" }
        val video = status.files.firstOrNull { it.role == "video" }
        val audio = status.files.firstOrNull { it.role == "audio" }
        if (status.files.size > 1 && video != null && audio != null) {
            // yt-dlp fetched separate streams: merge them like ffmpeg did on the PC.
            val merged = try {
                withContext(Dispatchers.IO) { MediaMerger.merge(File(video.path), File(audio.path), workdir) }
            } catch (_: Exception) {
                throw EngineError("Couldn't combine the video and audio on this tablet. Try another quality.")
            }
            val final = File(workdir, name.substringBeforeLast('.') + "." + merged.extension)
            status.files.forEach { File(it.path).delete() }
            return DownloadedFile(if (merged.renameTo(final)) final else merged, SavedKind.Video)
        }

        val single = File(status.files[0].path)
        val kind = if (item.isVideo || status.files[0].kind == "video") SavedKind.Video else SavedKind.Image
        val final = File(workdir, name)
        return DownloadedFile(if (single.renameTo(final)) final else single, kind)
    }
}
