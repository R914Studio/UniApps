package com.r914studio.unitv

// Channel logos, posters and backdrops (Coil keeps them on disk and in
// memory, scaled down), and the place the video shows. Port of the iPad
// app's Images.swift and PlayerSurface.

import android.widget.FrameLayout
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import coil.compose.AsyncImagePainter
import coil.compose.rememberAsyncImagePainter
import coil.request.ImageRequest

/** How big a picture is kept (longest side in pixels). */
enum class PictureSize(val px: Int) { Logo(200), Poster(520), Backdrop(1400) }

/** A picture from the web filling its frame (cropped), or `placeholder` until it has loaded. */
@Composable
fun RemoteImage(
    url: String,
    modifier: Modifier = Modifier,
    size: PictureSize = PictureSize.Poster,
    fit: Boolean = false,
    placeholder: @Composable BoxScope.() -> Unit,
) {
    val ok = url.startsWith("http://") || url.startsWith("https://")
    val context = LocalContext.current
    val painter = rememberAsyncImagePainter(
        if (ok) ImageRequest.Builder(context).data(url).size(size.px).build() else null
    )
    Box(modifier) {
        if (!ok || painter.state !is AsyncImagePainter.State.Success) placeholder()
        if (ok) {
            Image(
                painter, null, Modifier.fillMaxSize(),
                contentScale = if (fit) ContentScale.Fit else ContentScale.Crop,
            )
        }
    }
}

/**
 * Shows the app's one video view here. Only one place should show it at a
 * time; the last one shown takes the video. The full-screen place takes it
 * while full screen (or picture-in-picture) is on, the others while it is off.
 */
@Composable
fun PlayerSurface(modifier: Modifier = Modifier, fullscreen: Boolean = false) {
    val model = App.model
    val context = LocalContext.current
    val host = remember { FrameLayout(context).apply { setBackgroundColor(android.graphics.Color.BLACK) } }
    DisposableEffect(host) {
        model.player.addHost(host, fullscreen)
        model.player.route(model.fullscreen || model.inPip)
        onDispose {
            model.player.removeHost(host)
            model.player.route(model.fullscreen || model.inPip)
        }
    }
    LaunchedEffect(model.fullscreen, model.inPip) { model.player.route(model.fullscreen || model.inPip) }
    AndroidView({ host }, modifier.background(Color.Black))
}
