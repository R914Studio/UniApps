package com.r914studio.unidown

// The app and its one screen. Links arrive by pasting, from other apps' share
// sheets (text/plain) or as unidown://open?url=<link>, like the iPad app's
// deep link. Port of UniDownApp.swift.

import android.Manifest
import android.app.Application
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.HapticFeedbackConstants
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class App : Application() {
    val model by lazy { AppModel(PythonEngine()) }

    override fun onCreate() {
        super.onCreate()
        instance = this
        // Start Python straight away: the first link is then checked without waiting.
        PythonRuntime.start(this)
    }

    companion object {
        lateinit var instance: App
            private set
    }
}

class MainActivity : ComponentActivity() {
    private var storageAnswer: CompletableDeferred<Boolean>? = null
    private val storagePermission = registerForActivityResult(ActivityResultContracts.RequestPermission()) {
        storageAnswer?.complete(it)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        super.onCreate(savedInstanceState)
        val model = App.instance.model
        model.haptic = { h ->
            val view = window.decorView
            val constant = when (h) {
                Haptic.Light -> HapticFeedbackConstants.VIRTUAL_KEY
                Haptic.Selection -> HapticFeedbackConstants.CLOCK_TICK
                Haptic.Success -> if (Build.VERSION.SDK_INT >= 30) HapticFeedbackConstants.CONFIRM else HapticFeedbackConstants.VIRTUAL_KEY
                Haptic.Error -> if (Build.VERSION.SDK_INT >= 30) HapticFeedbackConstants.REJECT else HapticFeedbackConstants.LONG_PRESS
            }
            view.performHapticFeedback(constant)
        }
        model.saver = { files ->
            if (Build.VERSION.SDK_INT < 29 && !hasStorage()) {
                val answer = CompletableDeferred<Boolean>().also { storageAnswer = it }
                storagePermission.launch(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                if (!answer.await()) throw EngineError("Storage access is off. Allow it in Settings › Apps › UniDown › Permissions.")
            }
            withContext(Dispatchers.IO) { MediaSaver.save(applicationContext, files) }
        }
        model.sharer = { files -> MediaSaver.share(this, files) }
        setContent { ContentView(model) }
        if (savedInstanceState == null) handle(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    private fun hasStorage() =
        ContextCompat.checkSelfPermission(this, Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED

    private fun handle(intent: Intent?) {
        intent ?: return
        val model = App.instance.model
        val link = when (intent.action) {
            Intent.ACTION_SEND -> intent.getStringExtra(Intent.EXTRA_TEXT)?.let { LinkText.extractURL(it) }
            Intent.ACTION_VIEW -> intent.data?.takeIf { it.scheme == "unidown" }?.getQueryParameter("url")
            else -> null
        }
        if (!link.isNullOrEmpty()) model.open(link)
        // Diagnostics (adb): am start -n com.r914studio.unidown/.MainActivity --ez selftest true
        if (intent.getBooleanExtra("selftest", false)) {
            lifecycleScope.launch {
                val engine = PythonEngine()
                Log.i("UNIDOWN", "selftest: " + runCatching { engine.diagnostics("selftest") }.getOrElse { it.toString() })
            }
        }
    }

    @Suppress("unused")
    private fun open(uri: Uri) = handle(Intent(Intent.ACTION_VIEW, uri))
}
