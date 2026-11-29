package com.r914studio.unitv

// Picture settings, like the Picture panel of the iPad and Windows apps.
// On Android mpv draws with the tablet's graphics chip (OpenGL ES), as on
// Windows, so these work the same way as there:
//   - Deband, sharper scaling, smooth motion, brightness / contrast /
//     saturation / gamma: mpv's own GPU renderer.
//   - Sharpness: the Windows app's contrast-adaptive sharpening shader
//     (res/raw/sharpen.glsl).
// Left out: AI upscaling (Apple's MetalFX on the iPad, NVIDIA RTX on Windows)
// and RTX HDR, which need that hardware, and deinterlacing: the Android
// build of mpv comes without FFmpeg's video filters.

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.util.Locale

/** One set for everything that plays. Sliders run from -50 to 50 (0 = unchanged), sharpness 0 to 100. */
@Serializable
data class Picture(
    val deband: Boolean = true,
    @SerialName("hq_scaling") val hqScaling: Boolean = true,
    @SerialName("smooth_motion") val smoothMotion: Boolean = false,
    val sharpness: Double = 0.0,
    val brightness: Double = 0.0,
    val contrast: Double = 0.0,
    val saturation: Double = 0.0,
    val gamma: Double = 0.0,
) {
    /** The settings as mpv properties. */
    fun mpvProps(): List<Pair<String, String>> {
        val scaler = if (hqScaling) "ewa_lanczossharp" else "lanczos"
        return listOf(
            "brightness" to num0(brightness),
            "contrast" to num0(contrast),
            "saturation" to num0(saturation),
            "gamma" to num0(gamma),
            "deband" to yes(deband),
            "scale" to scaler,
            "cscale" to scaler,
            "interpolation" to yes(smoothMotion),
            "video-sync" to if (smoothMotion) "display-resample" else "audio",
            "glsl-shader-opts" to String.format(Locale.US, "sharpness=%.2f", sharpness.coerceIn(0.0, 100.0) / 100),
        )
    }
}

private fun yes(b: Boolean) = if (b) "yes" else "no"
private fun num0(v: Double) = String.format(Locale.US, "%.0f", v)

/** "1080p", "720p", "4K"…, from the decoded picture size. */
fun resolutionLabel(w: Int, h: Int): String? {
    if (w <= 0 || h <= 0) return null
    return when {
        w >= 3800 || h >= 2100 -> "4K"
        w >= 2500 || h >= 1400 -> "1440p"
        w >= 1900 || h >= 1000 -> "1080p"
        w >= 1270 || h >= 700 -> "720p"
        h >= 560 -> "576p"
        h >= 470 -> "480p"
        else -> "${h}p"
    }
}
