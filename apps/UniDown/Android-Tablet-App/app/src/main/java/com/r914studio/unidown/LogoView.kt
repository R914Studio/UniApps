package com.r914studio.unidown

// The UniDown wordmark, drawn from the same geometry as the web logo SVG
// (viewBox -4 0 532 120): "UNID", an "O" that is a download button, "WN".
// "UNI" and the "O" in gold, the other letters in ivory. Port of LogoView.swift.

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

private const val BOX_W = 532f
private const val BOX_H = 120f
private const val FONT = 104f

@Composable
fun LogoView(modifier: Modifier = Modifier) {
    val measurer = rememberTextMeasurer()
    Box(modifier.aspectRatio(BOX_W / BOX_H).semantics { contentDescription = "UniDown" }) {
        // feGaussianBlur glow behind the artwork
        Canvas(Modifier.fillMaxSize().blur(Dp(6f)).alpha(0.5f)) { logo(measurer) }
        Canvas(Modifier.fillMaxSize()) { logo(measurer) }
    }
}

private fun DrawScope.logo(measurer: TextMeasurer) {
    val k = size.width / BOX_W
    // Draw in logo units (font size in px at scale 1, independent of the screen density).
    scale(k, k, pivot = Offset.Zero) {
        val unit = Density(1f, 1f)
        val style = TextStyle(fontFamily = Theme.logoFont, fontWeight = FontWeight.Bold, fontSize = FONT.sp, letterSpacing = (2f / FONT).em)
        val gold = Brush.verticalGradient(listOf(Theme.logoTop, Theme.logoBottom), 0f, BOX_H)
        fun word(text: String, x: Float, brush: Brush?): Float {
            val layout = measurer.measure(text, style, density = unit)
            val y = 96f - layout.firstBaseline
            if (brush != null) drawText(layout, brush = brush, topLeft = Offset(4f + x, y))
            else drawText(layout, color = Theme.text, topLeft = Offset(4f + x, y))
            return layout.size.width.toFloat()
        }
        val dX = word("UNI", 0f, gold)
        word("D", dX, null)
        // the "O" is a download button
        val c = Offset(4f + 300f, 58f)
        drawCircle(gold, radius = 42f, center = c, style = Stroke(15f))
        val arrow = Path().apply {
            moveTo(c.x, c.y - 20); lineTo(c.x, c.y + 14)
            moveTo(c.x - 14, c.y + 1); lineTo(c.x, c.y + 15); lineTo(c.x + 14, c.y + 1)
        }
        drawPath(arrow, gold, style = Stroke(10f, cap = StrokeCap.Round, join = StrokeJoin.Round))
        word("WN", 352f, null)
    }
}
