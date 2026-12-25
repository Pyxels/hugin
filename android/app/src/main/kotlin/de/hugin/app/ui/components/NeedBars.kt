package de.hugin.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.bridge.HealthGap
import de.hugin.bridge.HealthShort

/** A night against the sleep it needed, or why there is none. */
class NeedBar(val short: HealthShort?, val gap: HealthGap?)

/** The least of the height on each side of the line, so that it is never at the edge. */
private const val LEAST_SIDE = 0.2f

/** A bar takes this much of its column, but is no wider than one of a week. */
private const val BAR_SHARE = 0.65f

/**
 * Nights as bars from a line at the sleep needed: what was short hangs below it, more stands above.
 * A cross stands for the watch not worn, a dashed bar for a night that is not here yet. [chosen]
 * has a line. The [label] stands at the end of the line, in the [labelRoom] it needs.
 */
@Composable
fun NeedBars(
    bars: List<NeedBar>,
    height: Dp,
    modifier: Modifier = Modifier,
    chosen: Int? = null,
    label: String? = null,
) {
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.bodySmall.copy(color = Palette.muted)
    val room = label?.let { labelRoom(it) } ?: 0.dp
    Canvas(modifier.fillMaxWidth().height(height)) {
        val end = size.width - room.toPx()
        val shares = bars.mapNotNull { it.short?.share?.toFloat() }
        val above = maxOf(LEAST_SIDE, -(shares.minOrNull() ?: 0f))
        val below = maxOf(LEAST_SIDE, shares.maxOrNull() ?: 0f)
        val line = size.height * above / (above + below)
        val unit = size.height / (above + below)
        val column = end / bars.size
        val width = minOf(column * BAR_SHARE, ChartMark.weekWidth.toPx())
        val gap = ChartMark.segmentGap.toPx()
        chosen?.let {
            val x = column * (it + 0.5f)
            drawLine(Palette.outline, Offset(x, 0f), Offset(x, size.height), ChartMark.line.toPx())
        }
        bars.forEachIndexed { index, bar ->
            val x = column * (index + 0.5f)
            val share = bar.short?.share?.toFloat()
            when {
                share != null -> drawNight(x, line, share * unit, width)
                bar.gap == HealthGap.NOT_WORN ->
                    drawCross(Offset(x, line + gap + ChartMark.cross.toPx()))
                bar.gap == HealthGap.NOT_HERE_YET -> drawMissing(x, line + gap, width)
            }
        }
        drawLine(Palette.text, Offset(0f, line), Offset(end, line), ChartMark.line.toPx())
        label?.let {
            val text = measurer.measure(it, style)
            val top = (line - text.size.height / 2f).coerceAtLeast(0f)
            drawText(text, topLeft = Offset(end + Space.tight.toPx(), top))
        }
    }
}

/** How wide a [label] at the end of a chart is, with the gap before it. */
@Composable
fun labelRoom(label: String): Dp {
    val text = rememberTextMeasurer().measure(label, MaterialTheme.typography.bodySmall)
    return with(LocalDensity.current) { text.size.width.toDp() } + Space.tight
}

private fun DrawScope.drawNight(x: Float, line: Float, length: Float, width: Float) {
    val gap = ChartMark.segmentGap.toPx()
    val end = (line + length).coerceIn(0f, size.height)
    val top = if (length > 0) line + gap else end
    val bottom = if (length > 0) end else line - gap
    // Also one with nearly what was needed is there.
    val height = maxOf(bottom - top, gap)
    drawRoundRect(
        Palette.sleepLight,
        Offset(x - width / 2, top),
        Size(width, height),
        CornerRadius(minOf(Radius.barEnd.toPx(), height / 2)),
    )
}

private fun DrawScope.drawMissing(x: Float, top: Float, width: Float) {
    val stroke = ChartMark.dayMarkLine.toPx()
    drawRoundRect(
        Palette.outline,
        Offset(x - width / 2, top + stroke / 2),
        Size(width, minOf(width * 1.5f, size.height - top - stroke)),
        CornerRadius(Radius.barEnd.toPx()),
        Stroke(
            stroke,
            pathEffect =
                PathEffect.dashPathEffect(
                    floatArrayOf(WeekMark.dash.toPx(), WeekMark.dashGap.toPx())
                ),
        ),
    )
}
