package de.hugin.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.bridge.HealthGauge

/**
 * A line with the normal range as its wide part and the value on it, or a line alone without a
 * [gauge]. A value [isOld] is a ring. The numbers stand beside it.
 */
@Composable
fun GaugeBar(gauge: HealthGauge?, modifier: Modifier = Modifier, isOld: Boolean = false) {
    Canvas(modifier.fillMaxWidth().height(ChartMark.gauge + ChartMark.line)) {
        drawTrack()
        if (gauge == null) return@Canvas
        val height = ChartMark.gauge.toPx()
        drawRoundRect(
            Palette.otherSport,
            Offset(size.width * gauge.from.toFloat(), (size.height - height) / 2),
            Size(size.width * (gauge.to - gauge.from).toFloat(), height),
            CornerRadius(height / 2),
        )
        gauge.at?.let { drawValue(it, ChartMark.gauge, isOld) }
    }
}

/** Values from 0 to 1 on a line, the last one larger: there is no range for them yet. */
@Composable
fun DotStrip(values: List<Double>, modifier: Modifier = Modifier) {
    Canvas(modifier.fillMaxWidth().height(ChartMark.gauge + ChartMark.line)) {
        drawTrack()
        values.dropLast(1).forEach {
            drawValue(it, ChartMark.outside, isOld = false, Palette.outline)
        }
        values.lastOrNull()?.let { drawValue(it, ChartMark.gauge, isOld = false) }
    }
}

private fun DrawScope.drawTrack() {
    val line = ChartMark.gaugeLine.toPx()
    drawRoundRect(
        Palette.track,
        Offset(0f, (size.height - line) / 2),
        Size(size.width, line),
        CornerRadius(line / 2),
    )
}

private fun DrawScope.drawValue(
    at: Double,
    width: Dp,
    isOld: Boolean,
    color: Color = Palette.text,
) {
    val radius = width.toPx() / 2
    val x = (size.width * at.toFloat()).coerceIn(radius, size.width - radius)
    drawDot(Offset(x, center.y), width, color, isOld)
}

/** With a gap around it, to show on every ground. */
internal fun DrawScope.drawDot(center: Offset, width: Dp, color: Color, isRing: Boolean = false) {
    val radius = width.toPx() / 2
    val line = ChartMark.line.toPx()
    drawCircle(Palette.surface, radius + line / 2, center)
    if (isRing) drawCircle(Palette.outline, radius - line, center, style = Stroke(line))
    else drawCircle(color, radius - line / 2, center)
}
