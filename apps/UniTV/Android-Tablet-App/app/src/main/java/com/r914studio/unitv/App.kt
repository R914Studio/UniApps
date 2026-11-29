package com.r914studio.unitv

// The app object: the one model (lists, player, downloads) for the whole
// time the app runs, and the picture loader. Plus the service that keeps
// the app running in the background while something plays or downloads.

import android.annotation.SuppressLint
import android.app.Application
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import coil.ImageLoader
import coil.ImageLoaderFactory
import coil.disk.DiskCache
import coil.memory.MemoryCache

class App : Application(), ImageLoaderFactory {
    companion object {
        @SuppressLint("StaticFieldLeak")
        lateinit var context: Context
            private set
        lateinit var model: AppModel
            private set
    }

    override fun onCreate() {
        super.onCreate()
        context = this
        model = AppModel(this)
    }

    // Channel logos, posters and backdrops: downloaded once to a disk cache,
    // scaled down, and kept in memory while they are being shown.
    override fun newImageLoader(): ImageLoader = ImageLoader.Builder(this)
        .okHttpClient(http)
        .memoryCache { MemoryCache.Builder(this).maxSizePercent(0.2).build() }
        .diskCache { DiskCache.Builder().directory(cacheDir.resolve("UNITV/images")).maxSizeBytes(400L * 1024 * 1024).build() }
        .crossfade(false)
        .build()
}

/**
 * Keeps UniTV running in the background (sound, picture-in-picture,
 * downloads) with a notification, the Android way. Started while something
 * plays or downloads, stopped when neither does.
 */
class KeepAliveService : Service() {
    companion object {
        private const val CHANNEL = "unitv.playback"
        private const val ID = 1
        private var running = false

        /** Starts, updates or stops the service to match what the app is doing. */
        fun update(context: Context, playing: String?, downloading: Boolean) {
            val needed = playing != null || downloading
            val intent = Intent(context, KeepAliveService::class.java)
                .putExtra("playing", playing)
                .putExtra("downloading", downloading)
            try {
                if (needed) {
                    if (running) context.startService(intent) else context.startForegroundService(intent)
                } else if (running) {
                    context.stopService(intent)
                }
            } catch (e: Exception) {
                // Android doesn't allow starting it from the background; the app keeps going while it can.
            }
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val playing = intent?.getStringExtra("playing")
        val downloading = intent?.getBooleanExtra("downloading", false) ?: false
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, "Playing and downloading", NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val text = when {
            playing != null && downloading -> "Playing $playing · downloading"
            playing != null -> "Playing $playing"
            else -> "Downloading for offline viewing"
        }
        val notification: Notification = NotificationCompat.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle("UniTV")
            .setContentText(text)
            .setContentIntent(open)
            .setOngoing(true)
            .setSilent(true)
            .build()
        var type = 0
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            if (playing != null) type = type or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
            if (downloading) type = type or ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
            if (type == 0) type = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
        }
        try {
            ServiceCompat.startForeground(this, ID, notification, type)
            running = true
        } catch (e: Exception) {
            stopSelf()
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        running = false
        super.onDestroy()
    }
}
