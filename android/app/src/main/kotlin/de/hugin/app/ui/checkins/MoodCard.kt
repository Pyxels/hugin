package de.hugin.app.ui.checkins

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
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
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Density
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.ChartDays
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LegendItem
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.oneDecimal
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.CheckInPart
import de.hugin.bridge.Mood
import de.hugin.bridge.MoodAverage
import de.hugin.bridge.MoodComparison
import de.hugin.bridge.MoodPoint
import de.hugin.bridge.MoodSpan
import de.hugin.bridge.MoodTopic
import java.time.LocalDate

private const val WORST = 1
private const val BEST = 5

/** The ratings over time. [onOpen] shows a day of them. */
@Composable
fun MoodCard(core: Core, today: LocalDate, onOpen: (LocalDate) -> Unit) {
    var span by rememberSaveable { mutableStateOf(MoodSpan.FOUR_WEEKS) }
    // The first day of the chosen point.
    var chosen by rememberSaveable { mutableStateOf<LocalDate?>(null) }
    val mood = core.query(span, today) { it.mood(span, today) }?.value ?: return
    HuginCard {
        Text(
            stringResource(R.string.mood),
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleMedium,
        )
        PillPicker(
            MoodSpan.entries,
            span,
            label = { stringResource(it.label()) },
            onPick = {
                span = it
                chosen = null
            },
        )
        if (mood.morning == null && mood.evening == null) {
            NoneText(stringResource(R.string.mood_none))
            return@HuginCard
        }
        val point = mood.points.find { it.first == chosen && it.hasValue }
        MoodChart(mood, point) { chosen = it.first }
        ChartDays(mood.points.first().first, today)
        Averages(mood)
        ChosenPoint(point, onOpen)
    }
}

private fun MoodSpan.label() =
    when (this) {
        MoodSpan.FOUR_WEEKS -> R.string.mood_four_weeks
        MoodSpan.THREE_MONTHS -> R.string.weight_range_three_months
        MoodSpan.YEAR -> R.string.weight_range_year
    }

private val MoodPoint.hasValue
    get() = morning != null || evening != null

private fun MoodPoint.of(part: CheckInPart) =
    when (part) {
        CheckInPart.MORNING -> morning
        CheckInPart.EVENING -> evening
    }

private val CheckInPart.color
    get() =
        when (this) {
            CheckInPart.MORNING -> Palette.carbs
            CheckInPart.EVENING -> Palette.accent
        }

/** Where the points and the faces at the ends of the scale are. */
private class MoodPlot(size: Size, density: Density, private val count: Int) {
    val face = with(density) { IconSize.large.toPx() }
    private val marker = with(density) { ChartMark.marker.toPx() }
    val area =
        Rect(
            marker,
            face / 2,
            size.width - face - with(density) { Space.gap.toPx() } - marker,
            size.height - face / 2,
        )

    fun x(index: Int) = area.left + area.width * index / (count - 1)

    fun y(rating: Double) =
        area.bottom - area.height * ((rating - WORST) / (BEST - WORST)).toFloat()
}

@Composable
private fun MoodChart(mood: Mood, chosen: MoodPoint?, onPick: (MoodPoint) -> Unit) {
    val points = mood.points
    val withValue = points.filter { it.hasValue }
    val description = stringResource(R.string.mood_chart)
    val earlier = stringResource(R.string.mood_earlier)
    val later = stringResource(R.string.mood_later)
    val pick by rememberUpdatedState(onPick)
    /** Starts at the latest one. */
    fun step(by: Int): Boolean {
        val at = withValue.indexOf(chosen)
        val next = withValue.getOrNull(if (at < 0) withValue.lastIndex else at + by)
        next?.let(pick)
        return next != null
    }
    Canvas(
        Modifier.fillMaxWidth()
            .height(ChartMark.plot)
            .semantics {
                contentDescription = description
                customActions =
                    listOf(
                        CustomAccessibilityAction(earlier) { step(-1) },
                        CustomAccessibilityAction(later) { step(1) },
                    )
            }
            .pointerInput(points) {
                detectTapGestures { tap ->
                    val plot =
                        MoodPlot(
                            Size(size.width.toFloat(), size.height.toFloat()),
                            this,
                            points.size,
                        )
                    points.indices
                        .filter { points[it].hasValue }
                        .minBy { kotlin.math.abs(plot.x(it) - tap.x) }
                        .let { pick(points[it]) }
                }
            }
    ) {
        val plot = MoodPlot(size, this, points.size)
        for (rating in WORST..BEST) {
            val y = plot.y(rating.toDouble())
            drawLine(
                Palette.track,
                Offset(0f, y),
                Offset(plot.area.right + ChartMark.marker.toPx(), y),
                ChartMark.grid.toPx(),
            )
        }
        for (rating in listOf(WORST, BEST)) {
            val top = plot.y(rating.toDouble()) - plot.face / 2
            inset(size.width - plot.face, top, 0f, size.height - top - plot.face) {
                ratingFace(rating)
            }
        }
        chosen?.let {
            val x = plot.x(points.indexOf(it))
            val line = ChartMark.line.toPx()
            drawLine(Palette.outline, Offset(x, 0f), Offset(x, size.height), line)
        }
        // The morning last, as its gaps let the evening through.
        for (part in listOf(CheckInPart.EVENING, CheckInPart.MORNING)) {
            drawMood(plot, part, points.map { it.of(part) })
        }
        chosen?.let { point ->
            for (part in listOf(CheckInPart.EVENING, CheckInPart.MORNING)) {
                val rating = point.of(part) ?: continue
                val at = Offset(plot.x(points.indexOf(point)), plot.y(rating))
                drawMark(part, at, ChartMark.marker.toPx() * 1.5f)
            }
        }
    }
}

/** Broken where a value is missing. One between two gaps is a mark of its own. */
private fun DrawScope.drawMood(plot: MoodPlot, part: CheckInPart, values: List<Double?>) {
    val path = Path()
    values.forEachIndexed { i, value ->
        if (value == null) return@forEachIndexed
        val at = Offset(plot.x(i), plot.y(value))
        val isFirst = values.getOrNull(i - 1) == null
        if (isFirst) path.moveTo(at.x, at.y) else path.lineTo(at.x, at.y)
        if (isFirst && values.getOrNull(i + 1) == null) drawMark(part, at, ChartMark.marker.toPx())
    }
    drawPath(path, part.color, style = moodStroke(part))
}

/** The morning is dashed. */
private fun DrawScope.moodStroke(part: CheckInPart): Stroke {
    val line = ChartMark.line.toPx()
    val dash = ChartMark.dot.toPx()
    return Stroke(
        line,
        cap = if (part == CheckInPart.MORNING) StrokeCap.Butt else StrokeCap.Round,
        join = StrokeJoin.Round,
        pathEffect =
            if (part == CheckInPart.MORNING)
                PathEffect.dashPathEffect(floatArrayOf(dash, dash * 0.75f))
            else null,
    )
}

/** Square for the morning, round for the evening. */
private fun DrawScope.drawMark(part: CheckInPart, center: Offset, side: Float) {
    if (part == CheckInPart.EVENING) {
        drawCircle(part.color, side / 2, center)
    } else {
        drawRect(part.color, center - Offset(side / 2, side / 2), Size(side, side))
    }
}

/** The legend, with the average of each line. */
@Composable
private fun Averages(mood: Mood) {
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.card),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        for (part in CheckInPart.entries) {
            val average =
                when (part) {
                    CheckInPart.MORNING -> mood.morning
                    CheckInPart.EVENING -> mood.evening
                } ?: continue
            val name = stringResource(part.short())
            LegendItem(stringResource(R.string.mood_average, name, average.oneDecimal())) {
                Canvas(Modifier.size(IconSize.large, ChartMark.marker)) {
                    val line = Path()
                    line.moveTo(0f, center.y)
                    line.lineTo(size.width, center.y)
                    drawPath(line, part.color, style = moodStroke(part))
                    drawMark(part, center, size.height)
                }
            }
        }
    }
}

private fun CheckInPart.short() =
    when (this) {
        CheckInPart.MORNING -> R.string.mood_morning
        CheckInPart.EVENING -> R.string.mood_evening
    }

/** As high without a point, so that a tap moves nothing. */
@Composable
private fun ChosenPoint(point: MoodPoint?, onOpen: (LocalDate) -> Unit) {
    StartAndEnd(
        Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        end = {
            if (point != null && point.first == point.last) {
                TextButton({ onOpen(point.first) }) { Text(stringResource(R.string.mood_open)) }
            }
        },
    ) {
        if (point == null) {
            Caption(stringResource(R.string.mood_hint))
            return@StartAndEnd
        }
        Column(Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
            val isDay = point.first == point.last
            Text(
                if (isDay) point.first.withWeekday()
                else
                    stringResource(
                        R.string.habits_week_months,
                        point.first.short(),
                        point.last.short(),
                    ),
                style = MaterialTheme.typography.labelLarge,
            )
            val values =
                CheckInPart.entries.mapNotNull { part ->
                    val rating = point.of(part) ?: return@mapNotNull null
                    val value =
                        if (isDay) stringResource(RatingWords[rating.toInt() - 1])
                        else rating.oneDecimal()
                    stringResource(R.string.mood_value, stringResource(part.short()), value)
                }
            Caption(values.joinToString(" · "))
        }
    }
}

/** What goes with a good or a bad mood. */
@Composable
fun MoodComparisonsCard(core: Core, today: LocalDate) {
    val comparisons = core.query(today) { it.moodComparisons(today) }?.value ?: return
    HuginCard {
        Text(
            stringResource(R.string.mood_goes_with),
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleMedium,
        )
        if (comparisons.isEmpty()) {
            About(stringResource(R.string.mood_goes_with_none))
            return@HuginCard
        }
        Caption(stringResource(R.string.mood_goes_with_about))
        comparisons.forEach { Comparison(it) }
    }
}

@Composable
private fun Comparison(comparison: MoodComparison) {
    val (with, without) = comparison.topic.texts()
    Column(Modifier.padding(top = Space.tight)) {
        Side(with, comparison.withTopic, Palette.text, MaterialTheme.typography.labelLarge)
        Side(without, comparison.without, Palette.muted, MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun Side(text: String, average: MoodAverage, color: Color, style: TextStyle) {
    val days = average.days.toInt()
    StartAndEnd(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        end = {
            Row(
                Modifier.padding(start = Space.gap),
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(average.average.oneDecimal(), color = color, style = style)
                Caption(pluralStringResource(R.plurals.mood_days, days, days))
            }
        },
    ) {
        Text(text, color = color, style = style)
    }
}

/** With the topic and without it. */
@Composable
private fun MoodTopic.texts(): Pair<String, String> =
    when (this) {
        is MoodTopic.Sleep ->
            stringResource(R.string.mood_sleep) to stringResource(R.string.mood_sleep_less)
        is MoodTopic.Signal ->
            stringResource(R.string.mood_signal) to stringResource(R.string.mood_signal_green)
        is MoodTopic.Workout ->
            stringResource(R.string.mood_workout) to stringResource(R.string.mood_without)
        is MoodTopic.Habit ->
            stringResource(R.string.mood_habit, name) to stringResource(R.string.mood_without)
        is MoodTopic.Avoided ->
            stringResource(R.string.mood_habit, name) to stringResource(R.string.mood_without)
        is MoodTopic.Tag ->
            stringResource(R.string.mood_tag, name) to stringResource(R.string.mood_tag_without)
    }
