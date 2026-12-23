package de.hugin.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import de.hugin.app.ui.oneDecimal
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.ChartDot
import de.hugin.bridge.ChartLine
import de.hugin.bridge.HealthTrend
import java.time.LocalDate

/** A trend at a glance: the line over a light fill, with a marker on the last value. */
@Composable
fun Sparkline(line: ChartLine, modifier: Modifier = Modifier) {
    Canvas(modifier.fillMaxWidth().height(ChartMark.sparkline)) {
        val inset = ChartMark.marker.toPx() / 2
        val plot = Plot(line, Rect(0f, inset, size.width - inset, size.height - inset))
        drawFill(plot)
        drawLine(plot.path())
        drawMarker(plot.end)
    }
}

/** The last days as a thin line, broken where one has no value, with a marker on the latest. */
@Composable
fun SmallSparkline(trend: HealthTrend, modifier: Modifier = Modifier) {
    Canvas(modifier.fillMaxWidth().height(ChartMark.sparklineSmall)) {
        val inset = ChartMark.marker.toPx() / 2
        val width = size.width - 2 * inset
        val height = size.height - 2 * inset
        val points =
            trend.values.mapIndexed { i, value ->
                value?.let {
                    val y = (trend.high - it.toDouble()) / (trend.high - trend.low)
                    Offset(
                        inset + width * i / trend.values.lastIndex,
                        inset + height * y.toFloat(),
                    )
                }
            }
        val path = Path()
        points.forEachIndexed { i, point ->
            if (point == null) return@forEachIndexed
            if (points.getOrNull(i - 1) == null) path.moveTo(point.x, point.y)
            // Also after moving there: a day between two gaps is a dot.
            path.lineTo(point.x, point.y)
        }
        drawLine(path)
        points.lastOrNull { it != null }?.let { drawMarker(it) }
    }
}

/** A trend line with the single values it comes from as [dots], and its scale at the end. */
@Composable
fun LineChart(
    line: ChartLine,
    dots: List<ChartDot>,
    modifier: Modifier = Modifier,
    label: (Double) -> String = Double::oneDecimal,
) {
    val measurer = rememberTextMeasurer()
    val labelStyle = MaterialTheme.typography.bodySmall.copy(color = Palette.muted)
    Canvas(modifier.fillMaxWidth().height(ChartMark.plot)) {
        val ticks = listOf(line.high, (line.high + line.low) / 2, line.low)
        val labels = ticks.map { measurer.measure(label(it), labelStyle) }
        val labelHeight = labels.maxOf { it.size.height }
        val right = size.width - labels.maxOf { it.size.width } - Space.gap.toPx()
        val inset = ChartMark.marker.toPx() / 2
        val plot =
            Plot(
                line,
                Rect(inset, labelHeight / 2f, right - inset, size.height - labelHeight / 2f),
            )
        ticks.zip(labels).forEach { (tick, label) ->
            val y = plot.y(tick)
            drawLine(Palette.track, Offset(0f, y), Offset(right, y), ChartMark.grid.toPx())
            drawText(label, topLeft = Offset(size.width - label.size.width, y - labelHeight / 2f))
        }
        dots.forEach {
            val center = Offset(plot.x(it.index.toInt()), plot.y(it.value))
            drawCircle(Palette.outline, ChartMark.dot.toPx() / 2, center, ChartMark.DOT_ALPHA)
        }
        drawLine(plot.path())
        drawMarker(plot.end)
    }
}

/** The first and the last day under a [LineChart]. */
@Composable
fun ChartDays(start: LocalDate, end: LocalDate) {
    val isOneDay = start == end
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = if (isOneDay) Arrangement.End else Arrangement.SpaceBetween,
    ) {
        if (!isOneDay) DayLabel(start)
        DayLabel(end)
    }
}

@Composable
private fun DayLabel(day: LocalDate) {
    Text(day.short(), color = Palette.muted, style = MaterialTheme.typography.bodySmall)
}

/** Where the values of [line] land in [area]. A single value sits at the end. */
private class Plot(val line: ChartLine, val area: Rect) {
    private val last = line.values.lastIndex

    fun x(index: Int): Float = if (last == 0) area.right else area.left + area.width * index / last

    fun y(value: Double): Float =
        area.bottom - area.height * ((value - line.low) / (line.high - line.low)).toFloat()

    val end = Offset(area.right, y(line.values[last]))

    fun path() =
        Path().apply {
            line.values.forEachIndexed { i, value ->
                if (i == 0) moveTo(x(i), y(value)) else lineTo(x(i), y(value))
            }
        }
}

private fun DrawScope.drawFill(plot: Plot) {
    val fill = plot.path()
    fill.lineTo(plot.area.right, size.height)
    fill.lineTo(plot.x(0), size.height)
    fill.close()
    drawPath(fill, Palette.accent, alpha = ChartMark.FILL_ALPHA)
}

private fun DrawScope.drawLine(path: Path) {
    val stroke = Stroke(ChartMark.line.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
    drawPath(path, Palette.accent, style = stroke)
}

/** A gap in the surface colour keeps the marker apart from the line. */
private fun DrawScope.drawMarker(center: Offset) {
    val radius = ChartMark.marker.toPx() / 2
    drawCircle(Palette.surface, radius + ChartMark.segmentGap.toPx() / 2, center)
    drawCircle(Palette.accent, radius - ChartMark.segmentGap.toPx() / 2, center)
}
