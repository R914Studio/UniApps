package com.r914studio.unidown

// Colours and fonts, the same values as the iPad app's Theme.swift (and
// Web-App/static/styles.css): dark green carries the structure, golden yellow
// marks whatever is active or interactive.

import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

object Theme {
    /** bg.canvas: the page background, thumbnails. */
    val bg = Color(0xFF0A1F19)
    /** bg.surface: the search bar, cards, panels. */
    val panel = Color(0xFF0F3D2E)
    /** bg.raised: buttons, the selected tab. */
    val panel2 = Color(0xFF145A42)
    val hover = Color(0xFF1C6E51)
    /** Panel and card borders: gold.deep at 60%. */
    val border = Color(0xFF9C7A1E).copy(alpha = 0.6f)
    val text = Color(0xFFF3EBD3)
    val muted = Color(0xFF8FAE9E)
    val faint = Color(0xFF8FAE9E)
    /** gold: focus ring, current item, outlines of primary buttons. */
    val accent = Color(0xFFD4A72C)
    /** gold.bright: labels of primary buttons, highlights, progress. */
    val accentBright = Color(0xFFF2C94C)
    /** gold.deep: pressed state. */
    val accentDeep = Color(0xFF9C7A1E)
    val thumbBG = Color(0xFF0A1F19)
    val radius = 10.dp

    /** Gold logo gradient (top to bottom), as in the UniApps logos. */
    val logoTop = Color(0xFFF6D365)
    val logoBottom = Color(0xFFC9961E)
    fun logoGradient(height: Float) = Brush.verticalGradient(listOf(logoTop, logoBottom), 0f, height)

    // Fonts: Inter for UI text, Space Grotesk Bold for the logo (bundled, OFL).
    val inter = FontFamily(
        Font(R.font.inter_regular, FontWeight.Normal),
        Font(R.font.inter_medium, FontWeight.Medium),
        Font(R.font.inter_semibold, FontWeight.SemiBold),
        Font(R.font.inter_bold, FontWeight.Bold),
    )
    val logoFont = FontFamily(Font(R.font.space_grotesk_bold, FontWeight.Bold))
}
