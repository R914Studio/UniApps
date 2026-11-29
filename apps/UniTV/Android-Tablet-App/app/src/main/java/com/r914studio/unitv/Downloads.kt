package com.r914studio.unitv

// Movies and episodes saved on the tablet to watch offline. One download
// runs at a time, since providers usually allow a single connection; a
// paused or dropped download continues from where it stopped when the
// server allows it (the part already downloaded is kept next to the file).
// A foreground service keeps them going while the app is in the background.
// Port of the iPad app's Downloads.swift.

import android.os.StatFs
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import okhttp3.Request
import java.io.File
import java.io.FileOutputStream
import java.util.Locale

@Serializable
enum class DownloadKind { movie, episode }

@Serializable
enum class DownloadState { queued, downloading, paused, done, failed }

@Serializable
data class DownloadItem(
    /** Same as the watch-progress key: "m:<id>" or "e:<id>". */
    val id: String,
    val kind: DownloadKind,
    val mediaID: String,
    val title: String,
    /** Movies: year and category. Episodes: the episode's own title. */
    val subtitle: String,
    val image: String,
    val seriesID: String = "",
    val seriesTitle: String = "",
    val season: Int = 0,
    val episode: Int = 0,
    val durationSecs: Int = 0,
    val remoteURL: String,
    val fileName: String,
    val state: DownloadState = DownloadState.queued,
    val received: Long = 0,
    val total: Long = 0,
    val added: Long = System.currentTimeMillis(),
    val error: String = "",
) {
    val fraction: Double get() = if (total > 0) received.toDouble() / total else 0.0
}

class Downloads {
    var items by mutableStateOf<List<DownloadItem>>(emptyList())
        private set

    private val scope = MainScope()
    private var job: Job? = null
    private var running: String? = null
    /** Automatic tries so far per download (after server errors / drops). */
    private val autoTries = HashMap<String, Int>()
    /** Paused by the user: no automatic resuming. */
    private val pausedByUser = HashSet<String>()
    /** Paused because something started playing online (one connection). */
    private val heldForPlayback = HashSet<String>()
    private val maxAutoTries = 5
    /** Retries waiting for their time. */
    private val retryJobs = HashMap<String, Job>()
    /** Told when downloading starts or stops (keeps the app alive meanwhile). */
    var onActivityChanged: (() -> Unit)? = null

    val folder: File
        get() = File(App.context.filesDir, "UNITV/Downloads").also { it.mkdirs() }

    private val listFile: File get() = appSupportFile("downloads.json")

    init {
        items = runCatching {
            json.decodeFromString(ListSerializer(DownloadItem.serializer()), listFile.readText())
        }.getOrDefault(emptyList())
        // Downloads that were running when the app was closed: continue from
        // what's there with Resume, or start again with Retry.
        items = items.map {
            if (it.state == DownloadState.queued || it.state == DownloadState.downloading) {
                if (canResume(it.id)) it.copy(state = DownloadState.paused, error = "")
                else it.copy(state = DownloadState.failed, error = "Stopped. Tap Retry to start again.")
            } else it
        }
        save()
    }

    /** A download is running or waiting to run (or to retry by itself). */
    val active: Boolean
        get() = running != null || retryJobs.isNotEmpty() ||
            items.any { it.state == DownloadState.queued || it.state == DownloadState.downloading }

    fun item(id: String): DownloadItem? = items.firstOrNull { it.id == id }

    /** Where a finished download is on the tablet. */
    fun localFile(id: String): File? {
        val item = item(id) ?: return null
        if (item.state != DownloadState.done) return null
        return File(folder, item.fileName).takeIf { it.exists() }
    }

    fun start(new: DownloadItem) {
        cancelJob(new.id)
        partFile(new.id).delete()
        items = items.filter { it.id != new.id } + new.copy(state = DownloadState.queued, received = 0, error = "")
        save()
        next()
    }

    fun retry(id: String) {
        autoTries.remove(id)
        pausedByUser.remove(id)
        val item = item(id) ?: return
        if (canResume(id)) resumeTask(id) else start(item)
    }

    /** Something started playing online: providers allow one connection, so running downloads pause until it stops. */
    fun holdForPlayback() {
        for (item in items.filter { it.state == DownloadState.downloading || it.state == DownloadState.queued }) {
            heldForPlayback.add(item.id)
            cancelJob(item.id)
            update(item.id, save = true) {
                it.copy(state = DownloadState.paused, error = "Paused while you watch (your provider allows one connection).")
            }
        }
        onActivityChanged?.invoke()
    }

    /** Playback stopped: continue the downloads it paused. */
    fun releaseAfterPlayback() {
        val held = heldForPlayback.toList()
        heldForPlayback.clear()
        for (id in held) if (item(id)?.state == DownloadState.paused && id !in pausedByUser) resumeTask(id)
    }

    /** After a server error or a dropped connection: try again by itself a few times, waiting longer each time (509 = the provider's limit). */
    private fun scheduleRetry(id: String, reason: String) {
        if (id in pausedByUser || id in heldForPlayback) return
        val tries = autoTries[id] ?: 0
        if (tries >= maxAutoTries) {
            update(id, save = true) { it.copy(error = "$reason Gave up after $tries tries.") }
            return
        }
        autoTries[id] = tries + 1
        val wait = 30 * (1 shl tries)
        update(id, save = true) { it.copy(error = "$reason Trying again in ${if (wait < 60) "$wait s" else "${wait / 60} min"}…") }
        retryJobs[id]?.cancel()
        retryJobs[id] = scope.launch {
            delay(wait * 1000L)
            retryJobs.remove(id)
            val item = item(id) ?: return@launch
            if ((item.state != DownloadState.paused && item.state != DownloadState.failed) || id in pausedByUser || id in heldForPlayback) return@launch
            if (canResume(id)) resumeTask(id) else start(item)
        }
    }

    /** The part downloaded so far of a download that isn't finished. */
    private fun partFile(id: String) = File(folder, id.replace(":", "-") + ".part")

    fun canResume(id: String): Boolean = partFile(id).let { it.exists() && it.length() > 0 }

    /** Pauses a running download, keeping what has been downloaded. */
    fun pause(id: String) {
        pausedByUser.add(id)
        cancelJob(id)
        update(id, save = true) { it.copy(state = DownloadState.paused, error = "") }
        next()
    }

    /** Continues a paused or dropped download from where it stopped (or starts it again if the server doesn't allow that). */
    fun resume(id: String) {
        pausedByUser.remove(id)
        heldForPlayback.remove(id)
        autoTries.remove(id)
        resumeTask(id)
    }

    private fun resumeTask(id: String) {
        retryJobs.remove(id)?.cancel()
        update(id, save = true) { it.copy(state = DownloadState.queued, error = "") }
        next()
    }

    /** Stops a running download and forgets it. */
    fun cancel(id: String) {
        cancelJob(id)
        retryJobs.remove(id)?.cancel()
        partFile(id).delete()
        items = items.filter { it.id != id }
        save()
        next()
    }

    fun delete(id: String) {
        val item = item(id) ?: return
        if (item.state != DownloadState.done) {
            cancel(id)
            return
        }
        File(folder, item.fileName).delete()
        items = items.filter { it.id != id }
        save()
    }

    fun deleteAll() {
        job?.cancel()
        running = null
        retryJobs.values.forEach { it.cancel() }
        retryJobs.clear()
        for (item in items) {
            File(folder, item.fileName).delete()
            partFile(item.id).delete()
        }
        items = emptyList()
        save()
        onActivityChanged?.invoke()
    }

    /** Bytes used by finished downloads. */
    val usedBytes: Long get() = items.filter { it.state == DownloadState.done }.sumOf { it.total }

    /** Free space on the tablet. */
    val freeBytes: Long get() = runCatching { StatFs(folder.path).availableBytes }.getOrDefault(0)

    private fun save() {
        val list = items
        writeAtomically(listFile, json.encodeToString(ListSerializer(DownloadItem.serializer()), list))
    }

    private fun update(id: String, save: Boolean, change: (DownloadItem) -> DownloadItem) {
        items = items.map { if (it.id == id) change(it) else it }
        if (save) save()
    }

    private fun cancelJob(id: String) {
        if (running == id) {
            job?.cancel()
            job = null
            running = null
        }
    }

    /** Starts the oldest waiting download if none is running. */
    private fun next() {
        if (running == null) {
            val item = items.firstOrNull { it.state == DownloadState.queued && it.id !in heldForPlayback }
            if (item != null) {
                running = item.id
                job = scope.launch { run(item) }
            }
        }
        onActivityChanged?.invoke()
    }

    private suspend fun run(item: DownloadItem) {
        val id = item.id
        update(id, save = true) { it.copy(state = DownloadState.downloading, error = "") }
        var outcome: Pair<Int, String>? = null // HTTP status (0 = network), reason
        try {
            outcome = withContext(Dispatchers.IO) { transfer(item) }
        } catch (e: CancellationException) {
            // Paused, cancelled or held: already handled.
            return
        } finally {
            if (running == id) {
                running = null
                job = null
            }
        }
        val result = outcome
        if (result == null) {
            // Finished.
            autoTries.remove(id)
            pausedByUser.remove(id)
        } else {
            val (status, reason) = result
            val resumable = canResume(id)
            update(id, save = true) {
                if (status == 0 && resumable) it.copy(state = DownloadState.paused, error = reason)
                else it.copy(state = DownloadState.failed, error = reason)
            }
            if (status == 0 || status == 509 || status == 429 || status >= 500) scheduleRetry(id, reason)
        }
        next()
    }

    /** Downloads `item`; null when it's done, else (HTTP status or 0 for network, reason). */
    private suspend fun transfer(item: DownloadItem): Pair<Int, String>? {
        val part = partFile(item.id)
        val have = if (part.exists()) part.length() else 0L
        val request = try {
            Request.Builder().url(item.remoteURL).apply { if (have > 0) header("Range", "bytes=$have-") }.build()
        } catch (e: IllegalArgumentException) {
            return 400 to "Bad address."
        }
        val call = http.newCall(request)
        val response = try {
            call.execute()
        } catch (e: Exception) {
            return 0 to "Stopped: ${e.message ?: "network error"}."
        }
        response.use { r ->
            val status = r.code
            if (status != 200 && status != 206) {
                val reason = when (status) {
                    509 -> "The provider's limit was reached (509)."
                    416 -> { part.delete(); "The server answered 416." }
                    else -> "The server answered $status."
                }
                return status to reason
            }
            // 200 to a range request: the server starts over.
            val append = status == 206 && have > 0
            val body = r.body ?: return status to "The server sent no video."
            val length = body.contentLength()
            val total = if (length > 0) (if (append) have + length else length) else 0L
            var received = if (append) have else 0L
            var lastShown = -1.0
            try {
                FileOutputStream(part, append).use { out ->
                    val input = body.byteStream()
                    val buf = ByteArray(256 * 1024)
                    while (true) {
                        if (!kotlinx.coroutines.currentCoroutineContext().isActive) {
                            call.cancel()
                            throw CancellationException()
                        }
                        val n = input.read(buf)
                        if (n < 0) break
                        out.write(buf, 0, n)
                        received += n
                        // Show it about every half percent, not for every packet.
                        val fraction = if (total > 0) received.toDouble() / total else 0.0
                        if (fraction - lastShown >= 0.005 || lastShown < 0) {
                            val first = lastShown < 0
                            lastShown = fraction
                            val r2 = received
                            withContext(Dispatchers.Main) {
                                update(item.id, save = first) { it.copy(state = DownloadState.downloading, received = r2, total = total) }
                            }
                        }
                    }
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                return 0 to "Stopped: ${e.message ?: "connection lost"}."
            }
            // Providers answer refused requests with a small error page.
            if (part.length() <= 1_000_000) {
                part.delete()
                return status to "The server sent no video."
            }
            val dest = File(folder, item.fileName)
            dest.delete()
            if (!part.renameTo(dest)) return 1 to "Could not save the file."
            val size = dest.length()
            withContext(Dispatchers.Main) {
                update(item.id, save = true) { it.copy(state = DownloadState.done, received = size, total = size, error = "") }
            }
            return null
        }
    }
}

/** "1.4 GB", "820 MB". */
fun formatBytes(bytes: Long): String {
    val b = bytes.toDouble()
    return when {
        b >= 1e9 -> String.format(Locale.US, "%.1f GB", b / 1e9)
        b >= 1e6 -> String.format(Locale.US, "%.0f MB", b / 1e6)
        b >= 1e3 -> String.format(Locale.US, "%.0f KB", b / 1e3)
        else -> "${bytes} bytes"
    }
}
