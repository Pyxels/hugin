package de.hugin.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import de.hugin.app.ui.checkins.color
import de.hugin.app.ui.letter
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthGap
import de.hugin.bridge.HealthPoint
import de.hugin.bridge.HealthRange
import de.hugin.bridge.HealthScale
import de.hugin.bridge.HealthWeekPoint
import java.time.LocalDate

/** A value with the range that was normal then. */
class BandPoint(
    val value: Double?,
    val normal: HealthRange?,
    val isOutside: Boolean = false,
    val isWatchOff: Boolean = false,
)

fun HealthPoint.inBand() =
    BandPoint(value, normal, isOutside = outside != null, isWatchOff = gap == HealthGap.NOT_WORN)

fun HealthWeekPoint.inBand() = BandPoint(value, normal)

/** How much a [BandChart] draws of its points. */
enum class BandDots {
    /** Each one, larger outside the range. */
    ALL,

    /** Only those outside, where there are too many. */
    OUTSIDE,

    /** Only the latest, for averages. */
    LATEST,
}

/** At the end of a chart, for the ends of its range. */
@Composable fun scaleWidth(): Dp = ChartMark.scale * LocalDensity.current.fontScale

/** The middle of the [index] of [count] columns, as wide together as the chart without [end]. */
fun Density.columnX(width: Float, index: Int, count: Int, end: Dp): Float =
    (width - end.toPx()) * (index + 0.5f) / count

/**
 * Values over time as a line over the band of what was normal, broken where a day has none. A cross
 * stands for days without the watch. [end] says what the ends of the band are, for the latest one.
 * [before] is the year before, or a goal, dashed. [singles] are what a trend comes from. A dotted
 * line stands at [since], a full one at [chosen]. [number] gives what is written above a point, or
 * below one that is too low: then each day stands for itself, and none is marked as the latest.
 */
@Composable
fun BandChart(
    points: List<BandPoint>,
    scale: HealthScale,
    height: Dp,
    modifier: Modifier = Modifier,
    dots: BandDots = BandDots.ALL,
    end: ((Double) -> String)? = null,
    before: List<Double?> = emptyList(),
    singles: List<Double?> = emptyList(),
    since: Int? = null,
    chosen: Int? = null,
    isOld: Boolean = false,
    number: ((BandPoint) -> String?)? = null,
) {
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.bodySmall.copy(color = Palette.muted)
    val room = if (end == null) 0.dp else scaleWidth()
    val strong = style.copy(color = Palette.text, fontWeight = FontWeight.ExtraBold)
    Canvas(modifier.fillMaxWidth().height(height)) {
        val texts = number?.let { text ->
            points.map { point ->
                text(point)?.let { measurer.measure(it, if (point.isOutside) strong else style) }
            }
        }
        val inset =
            ChartMark.latest.toPx() / 2 + (texts?.maxOfOrNull { it?.size?.height ?: 0 } ?: 0)
        val plot = BandPlot(points.size, scale, this, size, room, inset)
        drawBand(plot, points)
        if (end != null) {
            points
                .lastOrNull { it.normal != null }
                ?.normal
                ?.let {
                    drawEnds(plot, it, room, style) { value -> measurer.measure(end(value), style) }
                }
        }
        since?.let {
            // Between the day before and its first one.
            val x = plot.x(it) - plot.step / 2
            drawLine(
                Palette.outline,
                Offset(x, 0f),
                Offset(x, size.height),
                ChartMark.dayMarkLine.toPx(),
                pathEffect = dashes(ChartMark.line),
            )
        }
        chosen?.let {
            val x = plot.x(it)
            drawLine(Palette.outline, Offset(x, 0f), Offset(x, size.height), ChartMark.line.toPx())
        }
        drawValues(plot, before, Palette.outline, dashes(ChartMark.dot))
        singles.forEachIndexed { index, value ->
            if (value == null) return@forEachIndexed
            val at = Offset(plot.x(index), plot.y(value))
            drawCircle(Palette.outline, ChartMark.dot.toPx() / 2, at)
        }
        val color = if (dots == BandDots.LATEST) Palette.text else Palette.outline
        drawValues(plot, points.map { it.value }, color)
        drawCrosses(plot, points, isEach = number != null)
        val latest = points.indexOfLast { it.value != null }
        points.forEachIndexed { index, point ->
            val at = Offset(plot.x(index), plot.y(point.value ?: return@forEachIndexed))
            when {
                index == latest && number == null ->
                    drawDot(at, ChartMark.latest, Palette.text, isOld)
                point.isOutside && dots != BandDots.LATEST ->
                    drawDot(
                        at,
                        if (number == null) ChartMark.outside else ChartMark.latest,
                        Palette.text,
                    )
                dots == BandDots.ALL -> drawCircle(Palette.outline, ChartMark.dot.toPx() / 2, at)
            }
            texts?.get(index)?.let { drawNumber(it, at, isBelow = plot.isLow(point)) }
        }
    }
}

private class BandPlot(
    private val count: Int,
    private val scale: HealthScale,
    private val density: Density,
    private val size: Size,
    private val end: Dp,
    inset: Float,
) {
    val area = Rect(0f, inset, size.width - with(density) { end.toPx() }, size.height - inset)
    val step = area.width / count

    fun x(index: Int) = density.columnX(size.width, index, count, end)

    fun y(value: Double): Float {
        val span = scale.high - scale.low
        if (span <= 0) return area.center.y
        return area.bottom - area.height * ((value - scale.low) / span).toFloat()
    }

    fun isLow(point: BandPoint): Boolean {
        val low = point.normal?.low ?: return false
        return point.isOutside && (point.value ?: low) < low
    }

    /** An open end goes to the edge. */
    fun top(range: HealthRange) = range.high?.let { y(it) } ?: 0f

    fun bottom(range: HealthRange) = range.low?.let { y(it) } ?: size.height
}

/** Follows the range of each day. It goes on over days without one, but not before the first. */
private fun DrawScope.drawBand(plot: BandPlot, points: List<BandPoint>) {
    val known = points.mapIndexedNotNull { index, point ->
        point.normal?.let { plot.x(index) to it }
    }
    if (known.isEmpty()) return
    val left = known.first().first - plot.step / 2
    val right = plot.area.right
    val same = known.all { it.second == known.first().second }
    if (same) {
        val top = plot.top(known.first().second)
        drawRoundRect(
            Palette.track,
            Offset(left, top),
            Size(right - left, plot.bottom(known.first().second) - top),
            CornerRadius(Radius.barEnd.toPx()),
        )
        return
    }
    val band = Path()
    band.moveTo(left, plot.top(known.first().second))
    known.forEach { (x, range) -> band.lineTo(x, plot.top(range)) }
    band.lineTo(right, plot.top(known.last().second))
    band.lineTo(right, plot.bottom(known.last().second))
    known.asReversed().forEach { (x, range) -> band.lineTo(x, plot.bottom(range)) }
    band.lineTo(left, plot.bottom(known.first().second))
    band.close()
    drawPath(band, Palette.track)
}

private fun DrawScope.drawEnds(
    plot: BandPlot,
    range: HealthRange,
    room: Dp,
    style: TextStyle,
    measure: (Double) -> TextLayoutResult,
) {
    val x = size.width - room.toPx() + Space.tight.toPx()
    val texts = listOfNotNull(range.high, range.low).map { plot.y(it) to measure(it) }
    var lowest = 0f
    texts.forEach { (y, text) ->
        val height = text.size.height
        // Below each other where the range is narrow.
        val top = (y - height / 2f).coerceIn(lowest, maxOf(lowest, size.height - height))
        drawText(text, style.color, Offset(x, top))
        lowest = top + height
    }
}

private fun DrawScope.dashes(length: Dp): PathEffect =
    PathEffect.dashPathEffect(floatArrayOf(length.toPx(), length.toPx() * 0.75f))

private fun DrawScope.drawValues(
    plot: BandPlot,
    values: List<Double?>,
    color: Color,
    effect: PathEffect? = null,
) {
    val path = Path()
    values.forEachIndexed { index, value ->
        if (value == null) return@forEachIndexed
        val x = plot.x(index)
        val y = plot.y(value)
        if (values.getOrNull(index - 1) == null) path.moveTo(x, y)
        // Also after moving there: a day between two gaps is a dot.
        path.lineTo(x, y)
    }
    drawPath(
        path,
        color,
        style =
            Stroke(
                ChartMark.line.toPx(),
                cap = if (effect == null) StrokeCap.Round else StrokeCap.Butt,
                join = StrokeJoin.Round,
                pathEffect = effect,
            ),
    )
}

/** One for [isEach] day, or in the middle of days in a row. */
private fun DrawScope.drawCrosses(plot: BandPlot, points: List<BandPoint>, isEach: Boolean) {
    var from: Int? = null
    for (index in 0..points.size) {
        val isOff = points.getOrNull(index)?.isWatchOff == true
        val first = from
        if (first != null && (isEach || !isOff)) {
            val x = (plot.x(first) + plot.x(index - 1)) / 2
            drawCross(Offset(x, plot.area.center.y))
            from = null
        }
        if (isOff && from == null) from = index
    }
}

/** The watch was not worn. */
internal fun DrawScope.drawCross(center: Offset) {
    val half = ChartMark.cross.toPx() / 2
    for (side in listOf(-1, 1)) {
        drawLine(
            Palette.outline,
            center + Offset(-half, -half * side),
            center + Offset(half, half * side),
            ChartMark.line.toPx(),
            StrokeCap.Round,
        )
    }
}

private fun DrawScope.drawNumber(text: TextLayoutResult, at: Offset, isBelow: Boolean) {
    val gap = ChartMark.latest.toPx() / 2
    val x = (at.x - text.size.width / 2f).coerceIn(0f, maxOf(0f, size.width - text.size.width))
    val y = if (isBelow) at.y + gap else at.y - gap - text.size.height
    drawText(text, topLeft = Offset(x, y.coerceIn(0f, maxOf(0f, size.height - text.size.height))))
}

/**
 * What stands below the columns of a chart, by their index: the first and the last, and between
 * them what has room with a [gap]. The one [strongAt] stands out.
 */
@Composable
fun ChartAxis(
    count: Int,
    marks: List<Pair<Int, String>>,
    modifier: Modifier = Modifier,
    end: Dp = 0.dp,
    gap: Dp = Space.gap,
    strongAt: Int? = count - 1,
) {
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.bodySmall.copy(color = Palette.muted)
    val strong = style.copy(color = Palette.text, fontWeight = FontWeight.ExtraBold)
    val texts = marks.map { (at, text) ->
        at to measurer.measure(text, if (at == strongAt) strong else style)
    }
    val height = texts.maxOfOrNull { it.second.size.height } ?: 0
    Canvas(
        modifier
            .fillMaxWidth()
            .height(with(LocalDensity.current) { height.toDp() })
            .clearAndSetSemantics {}
    ) {
        val right = size.width - end.toPx()
        val taken = mutableListOf<ClosedFloatingPointRange<Float>>()
        val inOrder = listOfNotNull(texts.lastOrNull(), texts.firstOrNull()) + texts.drop(1)
        inOrder.forEach { (at, text) ->
            val width = text.size.width
            val x =
                (columnX(size.width, at, count, end) - width / 2f).coerceIn(
                    0f,
                    maxOf(0f, right - width),
                )
            val place = x - gap.toPx()..x + width + gap.toPx()
            if (taken.any { it.start < x + width && x < it.endInclusive }) return@forEach
            taken += place
            drawText(text, topLeft = Offset(x, 0f))
        }
    }
}

/** The letters of the weekdays below [days] in columns, where the [strong] one stands out. */
@Composable
fun DayLetters(days: List<LocalDate>, end: Dp = 0.dp, strong: LocalDate? = days.lastOrNull()) {
    val letters = days.mapIndexed { index, day -> index to day.dayOfWeek.letter() }
    ChartAxis(days.size, letters, end = end, gap = 0.dp, strongAt = days.indexOf(strong))
}

/** One of the lines of a chart over a year, for its legend. */
@Composable
fun YearLine(isBefore: Boolean) {
    Canvas(Modifier.size(IconSize.large, ChartMark.marker)) {
        drawLine(
            if (isBefore) Palette.outline else Palette.text,
            Offset(0f, center.y),
            Offset(size.width, center.y),
            ChartMark.line.toPx(),
            pathEffect = if (isBefore) dashes(ChartMark.dot) else null,
        )
    }
}
