package de.hugin.app.ui.targets

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.BandChart
import de.hugin.app.ui.components.BandDots
import de.hugin.app.ui.components.BandPoint
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardTitle
import de.hugin.app.ui.components.ChartAxis
import de.hugin.app.ui.components.DayLetters
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.YearLine
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.long
import de.hugin.app.ui.plan.BigNumber
import de.hugin.app.ui.plan.WeekArrows
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.plan.listed
import de.hugin.app.ui.plan.weekRange
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.bridge.FoodAndWeight
import de.hugin.bridge.FoodWeek
import de.hugin.bridge.FoodWeekDay
import de.hugin.bridge.FoodWeekState
import de.hugin.bridge.HealthScale
import de.hugin.bridge.WeekWeight
import java.time.LocalDate
import kotlin.math.abs
import kotlinx.coroutines.launch

/**
 * With the narrower edge of the card, which leaves room for the arrows, as far in as other cards.
 */
private val CardEdge = Space.card - Space.gap

/** One page for each week there is, the first one shown is that to open with. */
@Composable
fun rememberWeekPager(page: FoodAndWeight, today: LocalDate): PagerState {
    val opening = weekPage(page.openingWeek) - weekPage(page.firstWeek)
    return rememberPagerState(opening) { weekPage(today) - weekPage(page.firstWeek) + 1 }
}

/**
 * What was eaten and weighed, one week a page of [pager] from the [first] on. It takes the whole
 * width, for turning them. [shown] is there at once when coming back, or the screen would forget
 * how far it was scrolled.
 */
@Composable
fun FoodWeeks(
    core: Core,
    pager: PagerState,
    first: LocalDate,
    shown: FoodWeek,
    today: LocalDate,
    modifier: Modifier,
    onOpenDay: (LocalDate) -> Unit,
) {
    val last = pager.pageCount - 1
    val scope = rememberCoroutineScope()
    Box(Modifier.semantics { isTraversalGroup = true }) {
        HorizontalPager(
            pager,
            key = { weekPage(first) + it },
            verticalAlignment = Alignment.Top,
        ) { at ->
            val monday = first.plusWeeks(at.toLong())
            val read = core.query(monday, today) { it.foodWeek(monday, today) }?.value
            val week = read ?: shown.takeIf { it.start == monday }
            if (week != null) Box(modifier) { WeekCard(week, today, onOpenDay) }
            else {
                // As high until it is read: a shorter screen would scroll the arrows away.
                Box(modifier.alpha(0f).clearAndSetSemantics {}) { WeekCard(shown, today) {} }
            }
        }
        WeekArrows(
            // The week it is on its way to, after several fast taps.
            onTurn = {
                val to = (pager.targetPage + it).coerceIn(0, last)
                scope.launch { pager.animateScrollToPage(to, animationSpec = Motion.change()) }
            },
            modifier.padding(horizontal = Space.gap).padding(top = Space.gap).semantics {
                isTraversalGroup = true
                traversalIndex = -1f
            },
            hasPrevious = pager.targetPage > 0,
            hasNext = pager.targetPage < last,
        )
    }
}

@Composable
private fun WeekCard(week: FoodWeek, today: LocalDate, onOpenDay: (LocalDate) -> Unit) {
    HuginCard(contentPadding = PaddingValues(Space.gap)) {
        Title(week.start, today)
        Column(
            Modifier.padding(start = CardEdge, end = CardEdge, bottom = CardEdge),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            val eaten = week.eaten
            if (eaten == null) {
                NoneText(stringResource(R.string.food_week_none))
            } else {
                StartAndEnd(
                    Modifier.fillMaxWidth(),
                    end = {
                        week.target?.let {
                            Caption(stringResource(R.string.food_week_target, it.toDouble()))
                        }
                    },
                ) {
                    BigNumber(
                        stringResource(R.string.food_kcal_number, eaten.toDouble()),
                        stringResource(R.string.food_week_a_day),
                    )
                }
            }
            Days(week, today, onOpenDay)
            Legend(week)
            Counted(week)
        }
    }
}

/** The arrows lie beside it. */
@Composable
private fun Title(monday: LocalDate, today: LocalDate) {
    val name =
        when (weekPage(today) - weekPage(monday)) {
            0 -> stringResource(R.string.plan_this_week)
            1 -> stringResource(R.string.food_week_last)
            else -> null
        }
    val range = weekRange(monday, today)
    Column(
        Modifier.fillMaxWidth()
            .padding(horizontal = Space.touchTarget)
            .heightIn(min = Space.touchTarget)
            .semantics(mergeDescendants = true) { heading() },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            name ?: range,
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.titleMedium,
        )
        if (name != null) Caption(range, textAlign = TextAlign.Center)
    }
}

/** The columns, and below them on the same days the weight. A tap opens a day. */
@Composable
private fun Days(week: FoodWeek, today: LocalDate, onOpenDay: (LocalDate) -> Unit) {
    val days = week.days
    val dates = days.map { it.day }
    Box {
        Row(Modifier.matchParentSize()) {
            days.forEachIndexed { index, day ->
                val description = day.spoken(week.weight?.weighIns?.get(index))
                Box(
                    Modifier.weight(1f)
                        .fillMaxHeight()
                        .clip(MaterialTheme.shapes.small)
                        .clickable(
                            enabled = day.state != FoodWeekState.FUTURE,
                            role = Role.Button,
                        ) {
                            onOpenDay(day.day)
                        }
                        .semantics { contentDescription = description }
                )
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            Row(
                Modifier.fillMaxWidth().clearAndSetSemantics {},
                verticalAlignment = Alignment.Bottom,
            ) {
                days.forEach { DayColumn(it, Modifier.weight(1f)) }
            }
            week.weight?.let { Weight(it) }
            if (isLargeFont()) {
                DayLetters(dates, strong = today)
            } else {
                ChartAxis(
                    dates.size,
                    dates.mapIndexed { index, day -> index to day.dayOfWeek.short() },
                    gap = ChartMark.segmentGap,
                    strongAt = dates.indexOf(today),
                )
            }
        }
    }
}

private val FoodWeekDay.isLeftOut: Boolean
    get() = state == FoodWeekState.NOT_LOGGED || state == FoodWeekState.LEFT_OUT

/** What was eaten against the target of the day, with the number and a mark for training. */
@Composable
private fun DayColumn(day: FoodWeekDay, modifier: Modifier) {
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        if (day.training != 0) {
            Icon(
                painterResource(R.drawable.ic_run),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.muted,
            )
        }
        if (day.eaten > 0 && !day.isLeftOut && !isLargeFont()) {
            Text(
                stringResource(R.string.food_kcal_number, day.eaten),
                maxLines = 1,
                softWrap = false,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        val none = if (day.isLeftOut) 1.0 else 0.0
        val top = maxOf(day.height + day.over, day.targetAt ?: none).toFloat()
        Canvas(
            Modifier.padding(top = ChartMark.dotGap)
                .fillMaxWidth()
                .height(WeekMark.height * top + ChartMark.line)
        ) {
            fun y(share: Double) = size.height - (WeekMark.height * share.toFloat()).toPx()
            if (day.isLeftOut) {
                // As high as the chart before the first goal.
                drawDashed(y(day.targetAt ?: 1.0))
            } else {
                drawColumn(Palette.accent, y(day.height), size.height)
                if (day.over > 0) {
                    val foot = y(day.height) - ChartMark.segmentGap.toPx()
                    drawColumn(Palette.outline, y(day.height + day.over), foot)
                }
            }
            day.targetAt?.let { target ->
                val half = WeekMark.column.toPx() / 2 + ChartMark.segmentGap.toPx()
                drawLine(
                    Palette.text,
                    Offset(maxOf(0f, center.x - half), y(target)),
                    Offset(minOf(size.width, center.x + half), y(target)),
                    ChartMark.line.toPx(),
                )
            }
        }
    }
}

private fun DrawScope.drawColumn(color: Color, top: Float, foot: Float) {
    if (foot <= top) return
    val width = WeekMark.column.toPx()
    drawRoundRect(
        color,
        Offset(center.x - width / 2, top),
        Size(width, foot - top),
        CornerRadius(minOf(WeekMark.corner.toPx(), (foot - top) / 2)),
    )
}

private fun DrawScope.drawDashed(top: Float) {
    val line = ChartMark.dayMarkLine.toPx()
    val width = WeekMark.column.toPx() - line
    val dashes = floatArrayOf(WeekMark.dash.toPx(), WeekMark.dashGap.toPx())
    drawRoundRect(
        Palette.outline,
        Offset(center.x - width / 2, top + line / 2),
        Size(width, size.height - top - line),
        CornerRadius(WeekMark.corner.toPx()),
        Stroke(line, pathEffect = PathEffect.dashPathEffect(dashes)),
    )
}

/** Friday, 2,690 kcal, target 2,110, 80.1 kg */
@Composable
private fun FoodWeekDay.spoken(weighIn: Double?): String =
    listOfNotNull(
            day.dayOfWeek.long(),
            when {
                state == FoodWeekState.NOT_LOGGED -> stringResource(R.string.food_week_not_logged)
                state == FoodWeekState.FUTURE -> null
                else -> stringResource(R.string.food_kcal, eaten)
            },
            stringResource(R.string.food_week_left_out).takeIf {
                state == FoodWeekState.LEFT_OUT
            },
            target?.let { stringResource(R.string.food_week_target, it.toDouble()) },
            stringResource(R.string.food_week_for_training, training.toDouble()).takeIf {
                training != 0
            },
            weighIn?.let { stringResource(R.string.weight_kg, it) },
        )
        .joinToString()

/** 80.0 kg, 0.25 less in the week, with the weigh-ins, the trend and the goal. */
@Composable
private fun Weight(weight: WeekWeight) {
    val kg = stringResource(R.string.weight_kg, weight.kg)
    val change = weight.change
    CardTitle(
        stringResource(R.string.weight),
        when {
            change == null -> kg
            change < 0 -> stringResource(R.string.food_week_less, kg, abs(change).short())
            change > 0 -> stringResource(R.string.food_week_more, kg, change.short())
            else -> stringResource(R.string.food_week_same, kg)
        },
    )
    val steps = weight.trend.lastIndex
    val goal =
        if (weight.goal.isEmpty()) emptyList()
        else {
            val (from, to) = weight.goal
            weight.trend.indices.map { from + (to - from) * it / steps }
        }
    BandChart(
        weight.trend.map { BandPoint(it, normal = null) },
        HealthScale(weight.low, weight.high),
        ChartMark.weekLine,
        dots = BandDots.LATEST,
        before = goal,
        singles = weight.weighIns,
    )
}

/** What there is to see in this week. */
@Composable
private fun Legend(week: FoodWeek) {
    val hasTarget = week.days.any { it.targetAt != null }
    val hasTrend = week.weight != null
    FlowRow(
        Modifier.clearAndSetSemantics {},
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        if (week.days.any { it.height > 0 && !it.isLeftOut }) {
            Entry(R.string.food_legend_eaten) { Square(Palette.accent) }
        }
        if (week.days.any { it.over > 0 && !it.isLeftOut }) {
            Entry(R.string.food_legend_over) { Square(Palette.outline) }
        }
        if (hasTarget || hasTrend) {
            Entry(
                when {
                    !hasTrend -> R.string.food_legend_target
                    !hasTarget -> R.string.food_legend_trend
                    else -> R.string.food_legend_target_and_trend
                }
            ) {
                YearLine(isBefore = false)
            }
        }
        if (week.weight?.goal?.isNotEmpty() == true) {
            Entry(R.string.food_legend_goal) { YearLine(isBefore = true) }
        }
        if (week.days.any { it.isLeftOut }) {
            Entry(R.string.food_legend_not_counted) { DashedSquare() }
        }
    }
}

@Composable
private fun Entry(text: Int, mark: @Composable () -> Unit) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(ChartMark.dotGap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        mark()
        Caption(stringResource(text))
    }
}

@Composable
private fun Square(color: Color) {
    Box(Modifier.size(ChartMark.marker).background(color, RoundedCornerShape(ChartMark.segmentGap)))
}

@Composable
private fun DashedSquare() {
    Canvas(Modifier.size(ChartMark.marker)) {
        val line = ChartMark.dayMarkLine.toPx()
        val dash = ChartMark.segmentGap.toPx()
        drawRoundRect(
            Palette.outline,
            Offset(line / 2, line / 2),
            Size(size.width - line, size.height - line),
            CornerRadius(dash),
            Stroke(line, pathEffect = PathEffect.dashPathEffect(floatArrayOf(dash, dash))),
        )
    }
}

/** Which days count nowhere, if there are any. */
@Composable
private fun Counted(week: FoodWeek) {
    val leftOut = week.days.filter { it.isLeftOut }
    if (leftOut.isEmpty() || week.counted == 0u) return
    Column(
        Modifier.fillMaxWidth()
            .background(Palette.ground, MaterialTheme.shapes.small)
            .padding(horizontal = Space.card, vertical = Space.gap)
            .semantics(mergeDescendants = true) {}
    ) {
        Text(
            stringResource(
                R.string.food_week_counted,
                week.counted.toString(),
                week.finished.toString(),
            ),
            style = MaterialTheme.typography.labelLarge,
        )
        val days = listed(leftOut.map { it.day.dayOfWeek.long() })
        Caption(stringResource(R.string.food_week_leaves_out, days))
    }
}
