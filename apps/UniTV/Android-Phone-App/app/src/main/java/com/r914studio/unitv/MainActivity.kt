package com.r914studio.unitv

// The one screen, upright. Also: picture-in-picture (by itself when leaving
// the app while something plays, with rewind / play-pause / forward buttons),
// full screen turned sideways without the system bars, and keeping the screen
// on while playing.

import android.app.PendingIntent
import android.app.PictureInPictureParams
import android.app.RemoteAction
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Bundle
import android.util.Rational
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.snapshotFlow
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val model get() = App.model

    private val pipReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            when (intent.getStringExtra("action")) {
                "back" -> model.player.skip(-SKIP_SECS)
                "toggle" -> model.togglePause()
                "forward" -> model.player.skip(SKIP_SECS)
            }
            updatePip()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        model.enterPip = { enterPip() }
        ContextCompat.registerReceiver(this, pipReceiver, IntentFilter(PIP_ACTION), ContextCompat.RECEIVER_NOT_EXPORTED)
        setContent { AppScreen() }
        demo(intent)
        // The notification that shows while something plays or downloads in the background.
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 1)
        }

        lifecycleScope.launch {
            snapshotFlow { model.player.isPlaying to model.player.timeline?.paused }.collect {
                // The screen stays on while something plays.
                if (model.player.isPlaying) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                updatePip()
            }
        }
        lifecycleScope.launch {
            snapshotFlow { model.fullscreen || model.inPip }.collect { full ->
                // Full screen hides the status and navigation bars (swipe from an edge to see them).
                val c = WindowCompat.getInsetsController(window, window.decorView)
                // The app is laid out upright; full screen turns the video sideways (either way round).
                if (!model.inPip) {
                    requestedOrientation = if (full) ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
                }
                if (full) {
                    c.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                    c.hide(WindowInsetsCompat.Type.systemBars())
                } else {
                    c.show(WindowInsetsCompat.Type.systemBars())
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        demo(intent)
    }

    /** adb: am start -n <app>/com.r914studio.unitv.MainActivity --ez demo true [--es screen movies|series|search] */
    private fun demo(intent: Intent?) {
        if (intent?.getBooleanExtra("demo", false) == true) model.loadDemo(intent.getStringExtra("screen"))
    }

    override fun onDestroy() {
        unregisterReceiver(pipReceiver)
        if (isFinishing && !isChangingConfigurations) {
            // Closed with Back: stop what plays.
            model.stop()
            model.enterPip = null
        }
        super.onDestroy()
    }

    private fun pipParams(): PictureInPictureParams {
        val b = PictureInPictureParams.Builder().setAspectRatio(Rational(16, 9))
        val paused = model.player.timeline?.paused ?: false
        fun action(id: Int, icon: Int, title: String, what: String) = RemoteAction(
            Icon.createWithResource(this, icon), title, title,
            PendingIntent.getBroadcast(this, id, Intent(PIP_ACTION).setPackage(packageName).putExtra("action", what), PendingIntent.FLAG_IMMUTABLE),
        )
        b.setActions(
            listOf(
                action(1, android.R.drawable.ic_media_rew, "Back 30 seconds", "back"),
                if (paused) action(2, android.R.drawable.ic_media_play, "Play", "toggle")
                else action(2, android.R.drawable.ic_media_pause, "Pause", "toggle"),
                action(3, android.R.drawable.ic_media_ff, "Forward 30 seconds", "forward"),
            )
        )
        // Swiping home while something plays goes into picture-in-picture by itself.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            b.setAutoEnterEnabled(model.player.isPlaying)
            b.setSeamlessResizeEnabled(true)
        }
        return b.build()
    }

    private fun updatePip() {
        runCatching { setPictureInPictureParams(pipParams()) }
    }

    private fun enterPip() {
        if (!model.player.isPlaying) return
        runCatching { enterPictureInPictureMode(pipParams()) }
    }

    /** Before Android 12, leaving the app while something plays opens picture-in-picture here. */
    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S && model.player.isPlaying) enterPip()
    }

    override fun onPictureInPictureModeChanged(isInPictureInPictureMode: Boolean, newConfig: Configuration) {
        super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
        model.inPip = isInPictureInPictureMode
        model.pictureOpen = false
        // Leaving picture-in-picture: back to the app (it resumes), or closed
        // with its ✕ / dragged away (it stops; see onStop).
        leftPip = !isInPictureInPictureMode
        if (leftPip && !lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) closeFromPip()
    }

    /** Picture-in-picture just ended; if the app stops rather than resumes, it was closed. */
    private var leftPip = false

    override fun onResume() {
        super.onResume()
        leftPip = false
    }

    override fun onStop() {
        super.onStop()
        if (leftPip) closeFromPip()
    }

    /** Closing the picture-in-picture window stops the video (and its sound). */
    private fun closeFromPip() {
        leftPip = false
        model.stop()
    }

    companion object {
        private const val PIP_ACTION = "com.r914studio.unitv.PIP"
    }
}
