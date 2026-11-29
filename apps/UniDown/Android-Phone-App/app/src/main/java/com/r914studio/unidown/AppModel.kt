package com.r914studio.unidown

// All app state (the native counterpart of Web-App/static/app.js). Port of
// the iPad app's AppModel.swift.

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** State of one download button (card or bulk), like the .busy/.done/.failed classes in app.js. */
sealed interface ButtonState {
    data object Idle : ButtonState
    data class Busy(val label: String, val fraction: Double?) : ButtonState
    data class Done(val label: String) : ButtonState
    data class Failed(val label: String) : ButtonState

    val isBusy: Boolean get() = this is Busy
}

enum class Haptic { Light, Success, Error, Selection }

class AppModel(
    private val engine: MediaEngine,
    private val scope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate),
) {
    var input by mutableStateOf("")
    var status by mutableStateOf("")
        private set
    var statusIsError by mutableStateOf(false)
        private set
    var isLoading by mutableStateOf(false)
        private set
    var result by mutableStateOf<AnalyzeResult?>(null)
        private set
    var filter by mutableStateOf(MediaFilter.All)
    val buttons = mutableStateMapOf<String, ButtonState>()
    val selectedQuality = mutableStateMapOf<Int, Int>()
    /** Image sizes read from the files when the source didn't report them. */
    val probedSizes = mutableStateMapOf<Int, PixelSize>()

    /** Set by the activity: haptics, saving to the gallery and the share sheet. */
    var haptic: (Haptic) -> Unit = {}
    var saver: suspend (List<DownloadedFile>) -> Unit = {}
    var sharer: (List<DownloadedFile>) -> Unit = {}

    private var lastAnalyzed = ""
    private var generation = 0
    private val resetJobs = mutableMapOf<String, Job>()

    // MARK: Status

    fun setStatus(message: String, error: Boolean = false) {
        status = message
        statusIsError = error
    }

    // MARK: Analyze

    fun analyze(raw: String) {
        val url = LinkText.extractURL(raw)
        if (url.isEmpty() || url == "https://") return
        val platform = LinkText.detect(url)
        if (platform == null) {
            setStatus("Please paste a valid HTTP or HTTPS URL.", error = true)
            return
        }
        generation += 1
        val gen = generation
        lastAnalyzed = raw.trim()
        isLoading = true
        result = null
        setStatus("Checking ${Platforms.info(platform).name} link…")

        scope.launch {
            try {
                val r = engine.analyze(url)
                if (gen != generation) return@launch
                show(r)
            } catch (e: Exception) {
                if (gen != generation) return@launch
                setStatus(e.message ?: "Something went wrong while reading that link.", error = true)
                haptic(Haptic.Error)
            }
            if (gen == generation) isLoading = false
        }
    }

    fun show(r: AnalyzeResult) {
        resetJobs.values.forEach { it.cancel() }
        resetJobs.clear()
        buttons.clear()
        selectedQuality.clear()
        probedSizes.clear()
        filter = MediaFilter.All
        result = r
        setStatus(r.foundMessage)
    }

    /**
     * Called whenever the text box changes: a paste (a jump of more than one
     * character) that contains a link is checked right away, like the web app.
     */
    fun inputChanged(old: String, new: String) {
        if (new.length - old.length <= 1) return
        val trimmed = new.trim()
        if (LinkText.detect(new) != null && trimmed != lastAnalyzed) analyze(new)
    }

    fun paste(text: String?) {
        if (text.isNullOrEmpty()) {
            setStatus("Tap the box above and choose Paste.")
            return
        }
        input = LinkText.extractURL(text)
        analyze(input)
    }

    /** A link opened from another app (share sheet or unidown://open?url=…). */
    fun open(link: String) {
        input = link
        analyze(link)
    }

    fun clear() {
        input = ""
        setStatus("")
    }

    // MARK: Downloads

    fun state(key: String): ButtonState = buttons[key] ?: ButtonState.Idle

    companion object {
        fun cardKey(index: Int) = "card-$index"
        fun bulkKey(filter: MediaFilter) = "bulk-${filter.key}"
    }

    fun qualityChanged(item: MediaItem, q: Int) {
        selectedQuality[item.index] = q
        val key = cardKey(item.index)
        if (!state(key).isBusy) buttons[key] = ButtonState.Idle
    }

    fun quality(item: MediaItem): Int = selectedQuality[item.index] ?: item.defaultQuality

    fun downloadItem(item: MediaItem) {
        scope.launch { runDownload(cardKey(item.index), listOf(item to quality(item))) }
    }

    /** Fills in an image's resolution when the source didn't report it. */
    suspend fun probeSize(item: MediaItem) {
        val token = result?.token ?: return
        if (!item.needsSizeProbe || probedSizes[item.index] != null) return
        val size = engine.imageSize(token, item.index)
        if (size != null && result?.token == token) probedSizes[item.index] = size
    }

    fun downloadAll(filter: MediaFilter) {
        val result = result ?: return
        val items = result.items.filter { filter == MediaFilter.All || it.kind == filter.key }
        scope.launch { runDownload(bulkKey(filter), items.map { it to it.defaultQuality }) }
    }

    private suspend fun runDownload(key: String, jobs: List<Pair<MediaItem, Int>>) {
        val result = result ?: return
        if (state(key).isBusy || jobs.isEmpty()) return
        resetJobs[key]?.cancel()
        buttons[key] = ButtonState.Busy("Preparing…", null)
        haptic(Haptic.Light)

        val files = mutableListOf<DownloadedFile>()
        try {
            for ((n, job) in jobs.withIndex()) {
                val prefix = if (jobs.size > 1) "${n + 1}/${jobs.size} · " else ""
                val file = engine.download(result.token, job.first, job.second) { p ->
                    scope.launch {
                        if (!state(key).isBusy) return@launch
                        val f = p.fraction
                        buttons[key] = if (f != null) {
                            ButtonState.Busy("${prefix}Downloading ${Math.round(f * 100)}%", f)
                        } else {
                            ButtonState.Busy("${prefix}Downloading ${Format.bytes(p.got)}", null)
                        }
                    }
                }
                files += file
            }
        } catch (e: Exception) {
            setStatus(e.message ?: "Download failed", error = true)
            finish(key, ButtonState.Failed("Failed, retry"))
            haptic(Haptic.Error)
            return
        }

        buttons[key] = ButtonState.Busy("Saving…", 1.0)
        try {
            saver(files)
            finish(key, ButtonState.Done("Saved ✓"))
            haptic(Haptic.Success)
            cleanUp(files)
        } catch (e: Exception) {
            // The gallery refused (permission or format): offer the files through the share sheet.
            if (e is EngineError) setStatus(e.message ?: "", error = true)
            sharer(files)
            finish(key, ButtonState.Done("Shared ✓"))
        }
    }

    private fun finish(key: String, newState: ButtonState) {
        buttons[key] = newState
        resetJobs[key]?.cancel()
        resetJobs[key] = scope.launch {
            delay(3_500)
            if (!state(key).isBusy) buttons[key] = ButtonState.Idle
        }
    }

    private suspend fun cleanUp(files: List<DownloadedFile>) = withContext(Dispatchers.IO) {
        files.forEach { it.file.parentFile?.deleteRecursively() }
    }
}
