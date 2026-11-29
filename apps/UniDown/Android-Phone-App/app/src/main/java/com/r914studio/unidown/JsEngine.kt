package com.r914studio.unidown

// Runs a JavaScript program and returns its console.log output. yt-dlp uses it
// (through unidown_native.run_js) to solve YouTube's player challenges. The
// iPad uses JavaScriptCore; here it is Android's JavaScript sandbox, the
// WebView's V8 engine in an isolated process.

import androidx.javascriptengine.IsolateStartupParameters
import androidx.javascriptengine.JavaScriptSandbox
import org.json.JSONObject
import java.util.concurrent.TimeUnit

object JsEngine {
    private var sandbox: JavaScriptSandbox? = null

    @Synchronized
    private fun sandbox(): JavaScriptSandbox {
        sandbox?.let { return it }
        if (!JavaScriptSandbox.isSupported()) throw IllegalStateException("JavaScript sandbox unavailable (update Android System WebView)")
        val s = JavaScriptSandbox.createConnectedInstanceAsync(App.instance).get(20, TimeUnit.SECONDS)
        sandbox = s
        return s
    }

    private const val CONSOLE = """
        var __out = [];
        var __log = function () { __out.push(Array.prototype.map.call(arguments, String).join(' ')); };
        var __quiet = function () {};
        var console = { log: __log, info: __log, warn: __quiet, error: __quiet, debug: __quiet };
        globalThis.console = console;
        '';
    """

    /** Called from Python threads (blocking). Same contract as the iPad's evaluator. */
    @JvmStatic
    fun run(code: String): String {
        var failure: String? = null
        var output = ""
        try {
            val sb = sandbox()
            val params = IsolateStartupParameters()
            if (sb.isFeatureSupported(JavaScriptSandbox.JS_FEATURE_ISOLATE_MAX_HEAP_SIZE)) {
                params.maxHeapSizeBytes = 512L * 1024 * 1024
            }
            sb.createIsolate(params).use { isolate ->
                isolate.evaluateJavaScriptAsync(CONSOLE).get(30, TimeUnit.SECONDS)
                try {
                    isolate.evaluateJavaScriptAsync(code).get(120, TimeUnit.SECONDS)
                } catch (e: Exception) {
                    failure = (e.cause ?: e).message ?: "JavaScript exception"
                }
                output = try {
                    isolate.evaluateJavaScriptAsync("__out.length ? __out.join('\\n') + '\\n' : ''").get(30, TimeUnit.SECONDS)
                } catch (_: Exception) {
                    ""
                }
            }
        } catch (e: Exception) {
            failure = (e.cause ?: e).message ?: "JavaScript engine unavailable"
            synchronized(this) { sandbox = null }
        }
        if (failure != null && output.isEmpty()) {
            // Same shape the yt-dlp solver prints on errors, so it reports it cleanly.
            return JSONObject().put("type", "error").put("error", failure).toString()
        }
        return output
    }
}
