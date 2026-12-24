package de.hugin.app.ui.components

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.unit.Dp
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette

/** [share] on its way from the last one; the first is there at once. Read it only while drawing. */
@Composable
fun movingShare(share: Double): State<Float> =
    animateFloatAsState(share.toFloat(), Motion.change(), label = "share")

/** Progress to a target, [share] from 0 to 1. The numbers stand beside it. */
@Composable
fun ProgressBar(
    share: Double,
    modifier: Modifier = Modifier,
    color: Color = Palette.accent,
    height: Dp = ChartMark.bar,
) {
    val shown = movingShare(share)
    Canvas(modifier.fillMaxWidth().height(height)) {
        drawPill(Palette.track, 0f, size.width)
        drawPill(color, 0f, size.width * shown.value)
    }
}

/** One segment for each of [total], the first [done] of them filled. */
@Composable
fun SegmentBar(done: Int, total: Int, modifier: Modifier = Modifier) {
    val shown = movingShare(done.toDouble())
    Canvas(modifier.fillMaxWidth().height(ChartMark.bar)) {
        val gap = ChartMark.segmentGap.toPx()
        val width = (size.width - gap * (total - 1)) / total
        repeat(total) {
            val start = it * (width + gap)
            drawPill(Palette.track, start, width)
            drawPill(Palette.accent, start, width * (shown.value - it).coerceIn(0f, 1f))
        }
    }
}

/**
 * The [parts] of a whole, always as many, over an empty track. Round at the [corner], or all the
 * way without one. A [mark] from 0 to 1 is a line across it, such as at a target.
 */
@Composable
fun SplitBar(
    parts: List<Pair<Double, Color>>,
    height: Dp,
    modifier: Modifier = Modifier,
    corner: Dp = height,
    mark: Double? = null,
) {
    val shares = parts.map { (share, color) -> movingShare(share) to color }
    Canvas(modifier.fillMaxWidth().height(height)) {
        val shown = shares.map { (share, color) -> share.value to color }.filter { it.first > 0 }
        val whole = shown.map { it.first }.sum()
        if (whole < ALMOST_ALL) drawPill(Palette.track, 0f, size.width)
        val gap = ChartMark.segmentGap.toPx()
        val room = size.width * whole.coerceAtMost(1f) - gap * (shown.size - 1)
        var start = 0f
        shown.forEach { (share, color) ->
            val width = (room * share / whole).coerceAtLeast(0f)
            drawPill(color, start, width, corner.toPx())
            start += width + gap
        }
        mark?.let { drawMark(it.toFloat()) }
    }
}

/** Longer than the bar is high, and with a gap around it, to show on every colour. */
private fun DrawScope.drawMark(share: Float) {
    val line = ChartMark.line.toPx()
    val gap = ChartMark.segmentGap.toPx()
    val start = (size.width * share - line / 2).coerceIn(0f, size.width - line)
    drawRect(Palette.surface, Offset(start - gap, 0f), Size(line + gap * 2, size.height))
    drawRect(Palette.text, Offset(start, -gap), Size(line, size.height + gap * 2))
}

/** Below it a bar is still filling: shares do not add up to exactly one. */
private const val ALMOST_ALL = 0.999f

private fun DrawScope.drawPill(color: Color, start: Float, width: Float, corner: Float = width) {
    val radius = minOf(corner, width / 2, size.height / 2)
    drawRoundRect(
        color,
        Offset(start, 0f),
        Size(width, size.height),
        CornerRadius(radius),
    )
}
