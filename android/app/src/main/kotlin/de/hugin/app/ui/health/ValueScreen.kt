package de.hugin.app.ui.health

import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.BandChart
import de.hugin.app.ui.components.BandDots
import de.hugin.app.ui.components.BandPoint
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardTitle
import de.hugin.app.ui.components.ChartAxis
import de.hugin.app.ui.components.ChosenPoint
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.LegendItem
import de.hugin.app.ui.components.NeedBar
import de.hugin.app.ui.components.NeedBars
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.RangeRow
import de.hugin.app.ui.components.Segments
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.YearLine
import de.hugin.app.ui.components.columnX
import de.hugin.app.ui.components.drawCross
import de.hugin.app.ui.components.inBand
import de.hugin.app.ui.components.picksPoint
import de.hugin.app.ui.components.scaleWidth
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.duration
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.DOT
import de.hugin.app.ui.plan.about
import de.hugin.app.ui.plan.inside
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.plan.range
import de.hugin.app.ui.settings.GroupScreen
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthAfter
import de.hugin.bridge.HealthChart
import de.hugin.bridge.HealthEffort
import de.hugin.bridge.HealthGap
import de.hugin.bridge.HealthMeasure
import de.hugin.bridge.HealthMoment
import de.hugin.bridge.HealthScale
import de.hugin.bridge.HealthSide
import de.hugin.bridge.HealthSpan
import de.hugin.bridge.HealthTimeOutside
import de.hugin.bridge.HealthValuePage
import java.time.DayOfWeek
import java.time.LocalDate
import kotlin.math.abs

/** A value over four weeks, three months or a year, when it was outside, and what it follows. */
@Composable
fun ValueScreen(
    core: Core,
    measure: HealthMeasure,
    moment: HealthMoment,
    onBack: () -> Unit,
    onOpenDay: (LocalDate) -> Unit,
) {
    var span by rememberSaveable { mutableStateOf(HealthSpan.FOUR_WEEKS) }
    val loaded = core.query(measure, span, moment) { span to it.healthValue(measure, span, moment) }
    val (shownSpan, page) = loaded?.value ?: return
    GroupScreen(
        stringResource(measure.label),
        onBack,
        about = stringResource(measure.about),
    ) {
        val isLarge = isLargeFont()
        Segments(
            HealthSpan.entries,
            span,
            label = { stringResource(if (isLarge) it.shortLabel else it.label) },
            onPick = { span = it },
            spoken = { stringResource(it.label) },
        )
        if (page.latest == null && page.average == null) {
            HuginCard { NoneText(stringResource(R.string.health_none_in_span)) }
            return@GroupScreen
        }
        // Another span begins without a chosen point.
        key(shownSpan) { ChartCard(measure, shownSpan, page, moment.today, onOpenDay) }
        SpanCard(measure, shownSpan, page)
        OutsideCard(measure, page, moment.today, onOpenDay)
        if (page.after.isNotEmpty()) AfterCard(measure, page.after)
    }
}

@get:StringRes
private val HealthMeasure.about: Int
    get() =
        when (this) {
            HealthMeasure.LOAD -> R.string.health_load_about
            HealthMeasure.HRV -> R.string.health_hrv_about
            HealthMeasure.RESTING_HEART_RATE -> R.string.health_resting_hr_about
            HealthMeasure.SLEEP -> R.string.health_sleep_about
            HealthMeasure.SLEEP_SCORE -> R.string.health_score_about
            HealthMeasure.BODY_BATTERY -> R.string.health_battery_about
        }

@get:StringRes
private val HealthSpan.label: Int
    get() =
        when (this) {
            HealthSpan.FOUR_WEEKS -> R.string.health_four_weeks
            HealthSpan.THREE_MONTHS -> R.string.weight_range_three_months
            HealthSpan.YEAR -> R.string.health_a_year
        }

@get:StringRes
private val HealthSpan.shortLabel: Int
    get() =
        when (this) {
            HealthSpan.FOUR_WEEKS -> R.string.health_four_weeks_short
            HealthSpan.THREE_MONTHS -> R.string.health_three_months_short
            HealthSpan.YEAR -> R.string.health_a_year_short
        }

/** A day or a week of the chart, and what TalkBack and a tap say of it. */
private class ChartPoint(
    val first: LocalDate,
    val last: LocalDate,
    val band: BandPoint,
    val need: NeedBar,
)

private fun HealthChart.points(): List<ChartPoint> =
    when (this) {
        is HealthChart.Days ->
            points.map {
                ChartPoint(it.day, it.day, it.inBand(), NeedBar(it.short, it.gap))
            }
        is HealthChart.Weeks ->
            weeks.map {
                ChartPoint(it.monday, it.monday.plusDays(6), it.inBand(), NeedBar(it.short, null))
            }
    }

@Composable
private fun ChartCard(
    measure: HealthMeasure,
    span: HealthSpan,
    page: HealthValuePage,
    today: LocalDate,
    onOpenDay: (LocalDate) -> Unit,
) {
    val points = page.chart.points()
    val scale = page.scale
    val isYear = page.chart is HealthChart.Weeks
    // The nights of sleep hang from what they needed.
    val isSleep = measure == HealthMeasure.SLEEP
    var chosen by rememberSaveable { mutableStateOf<LocalDate?>(null) }
    val withValue = points.indices.filter { points[it].band.value != null }
    val chosenAt = withValue.find { points[it].first == chosen }
    val point = chosenAt?.let { points[it] }
    val end = if (isSleep) 0.dp else scaleWidth()
    HuginCard {
        Head(measure, page, isYear, today)
        val description = chartText(measure, span, page.reach)
        if (isSleep) Caption(stringResource(R.string.health_more_than_needed))
        val picking =
            Modifier.picksPoint(
                description,
                withValue,
                chosenAt,
                x = { size, index -> columnX(size.width.toFloat(), index, points.size, end) },
            ) {
                chosen = points[it].first
            }
        if (isSleep) {
            NeedBars(points.map { it.need }, ChartMark.plot, picking, chosenAt)
            Caption(stringResource(R.string.health_less_than_needed))
        } else if (scale != null) {
            BandChart(
                points.map { it.band },
                scale,
                ChartMark.plot,
                picking,
                dots =
                    when (span) {
                        HealthSpan.FOUR_WEEKS -> BandDots.ALL
                        HealthSpan.THREE_MONTHS -> BandDots.OUTSIDE
                        HealthSpan.YEAR -> BandDots.LATEST
                    },
                end = measure.ends(),
                before = (page.chart as? HealthChart.Weeks)?.yearBefore.orEmpty(),
                chosen = chosenAt,
            )
        }
        ChartAxis(points.size, points.marks(span, today), end = end)
        Legend(page.chart, isSleep)
        ChosenPoint(
            point?.first,
            point?.last,
            text = { point?.let { measure.text(it, isSleep) }.orEmpty() },
            onOpenDay,
        )
    }
}

/** The number of this morning or the last weeks, and for how long it has been outside. */
@Composable
private fun Head(
    measure: HealthMeasure,
    page: HealthValuePage,
    isYear: Boolean,
    today: LocalDate,
) {
    val latest = page.latest
    val needed = page.sleepNeeded
    val average = page.average
    val (number, about) =
        when {
            isYear && average != null ->
                measure.text(average) to stringResource(R.string.health_average_of_weeks)
            needed != null && needed.minutes == 0L ->
                stringResource(R.string.health_enough) to needed.nightsText()
            needed != null -> {
                val nights = needed.nights.toInt()
                duration(abs(needed.minutes).toUInt()) to
                    pluralStringResource(
                        if (needed.minutes < 0) R.plurals.health_more_in_nights
                        else R.plurals.health_short_in_nights,
                        nights,
                        nights,
                    )
            }
            else -> {
                val value = latest?.value ?: return
                measure.text(value) to
                    if (latest.day != today) latest.day.named(today)
                    else if (measure == HealthMeasure.LOAD)
                        stringResource(R.string.health_times_usual)
                    else stringResource(R.string.health_this_morning_inside)
            }
        }
    StartAndEnd(
        Modifier.fillMaxWidth(),
        end = {
            latest
                ?.streak
                ?.takeIf { !isYear }
                ?.let {
                    Text(it.text(), style = MaterialTheme.typography.labelLarge)
                }
        },
    ) {
        FlowRow(
            Modifier.semantics(mergeDescendants = true) {},
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
        ) {
            Text(
                number,
                Modifier.alignByBaseline(),
                style = MaterialTheme.typography.displaySmall,
            )
            Text(
                about,
                Modifier.alignByBaseline(),
                color = Palette.muted,
                style = MaterialTheme.typography.titleSmall,
            )
        }
    }
}

/** HRV over 4 weeks, from 45 ms to 66 ms */
@Composable
private fun chartText(
    measure: HealthMeasure,
    span: HealthSpan,
    reach: HealthScale?,
): String {
    val name =
        stringResource(
            R.string.health_over,
            stringResource(measure.label),
            stringResource(span.label).inside(),
        )
    if (reach == null) return name
    return stringResource(
        R.string.health_chart,
        name,
        measure.text(reach.low),
        measure.text(reach.high),
    )
}

/** 58 ms, normal: 52 to 68 */
@Composable
private fun HealthMeasure.text(point: ChartPoint, isSleep: Boolean): String =
    listOfNotNull(
            point.band.value?.let { text(it) },
            if (isSleep) point.need.short?.let { shortText(it.minutes) }
            else
                point.band.normal
                    ?.let { text(it) }
                    ?.let { stringResource(R.string.signal_normal, it) },
        )
        .joinToString(DOT)

/** The first day, Mondays or months, and today. */
@Composable
private fun List<ChartPoint>.marks(span: HealthSpan, today: LocalDate): List<Pair<Int, String>> {
    val marks = mutableListOf<Pair<Int, String>>()
    forEachIndexed { index, point ->
        val day = point.first
        val isNewMonth = getOrNull(index - 1)?.first?.month.let { it != null && it != day.month }
        val text =
            when (span) {
                HealthSpan.FOUR_WEEKS ->
                    day.dayAndMonth().takeIf { index == 0 || day.dayOfWeek == DayOfWeek.MONDAY }
                HealthSpan.THREE_MONTHS ->
                    if (index == 0) day.dayAndMonth() else day.month.short().takeIf { isNewMonth }
                HealthSpan.YEAR ->
                    day.month.short().takeIf {
                        index == 0 || isNewMonth && day.monthValue % QUARTER == 0
                    }
            }
        if (index < lastIndex) text?.let { marks += index to it }
    }
    val last = lastOrNull() ?: return marks
    val isNow = today in last.first..last.last
    marks += lastIndex to if (isNow) stringResource(R.string.tab_today) else last.last.dayAndMonth()
    return marks
}

private const val QUARTER = 3

/** What the lines and the cross stand for, if they are there. */
@Composable
private fun Legend(chart: HealthChart, isSleep: Boolean) {
    when (chart) {
        is HealthChart.Days ->
            if (chart.points.any { it.gap == HealthGap.NOT_WORN }) {
                LegendItem(stringResource(R.string.health_not_worn)) {
                    Canvas(Modifier.size(IconSize.small)) { drawCross(center) }
                }
            }
        is HealthChart.Weeks -> {
            if (chart.yearBefore.isNotEmpty() && !isSleep) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.card)) {
                    LegendItem(stringResource(R.string.health_this_year)) {
                        YearLine(isBefore = false)
                    }
                    LegendItem(stringResource(R.string.health_year_before)) {
                        YearLine(isBefore = true)
                    }
                }
            }
            Caption(stringResource(R.string.health_week_points))
        }
    }
}

/** What is usual, normal or needed, and the average. Over a year how that has changed. */
@Composable
private fun SpanCard(measure: HealthMeasure, span: HealthSpan, page: HealthValuePage) {
    val average = page.average?.let { measure.text(it) }
    val latest = page.latest
    val numbers =
        if (span == HealthSpan.YEAR) {
            listOf(
                stringResource(R.string.health_four_weeks) to average,
                stringResource(R.string.health_year_ago) to page.yearAgo?.let { measure.text(it) },
                stringResource(R.string.health_change) to page.change?.let { measure.change(it) },
            )
        } else {
            listOf(
                stringResource(R.string.health_your_usual) to
                    latest?.usual?.let { measure.text(it) },
                if (measure == HealthMeasure.SLEEP)
                    stringResource(R.string.health_sleep_need) to
                        page.needed?.let { measure.text(it) }
                else
                    stringResource(R.string.health_your_normal) to
                        latest?.normal?.let { measure.text(it) },
                stringResource(span.label) to average,
            )
        }
    val known = numbers.mapNotNull { (name, value) -> value?.let { name to it } }
    if (known.isEmpty()) return
    HuginCard {
        if (isLargeFont()) {
            known.forEach { (name, value) ->
                StartAndEnd(
                    Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
                    end = { Text(value, style = MaterialTheme.typography.titleMedium) },
                ) {
                    Label(name)
                }
            }
        } else {
            FlowRow(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                known.forEach { (name, value) ->
                    Column(Modifier.semantics(mergeDescendants = true) {}) {
                        Caption(name)
                        Text(value, style = MaterialTheme.typography.titleLarge)
                    }
                }
            }
        }
    }
}

/** 4 higher */
@Composable
private fun HealthMeasure.change(change: Double): String =
    if (change == 0.0) stringResource(R.string.health_no_change)
    else
        stringResource(
            if (change > 0) R.string.health_higher else R.string.health_lower,
            ends()(abs(change)),
        )

/** Each time outside with what was going on then. */
@Composable
private fun OutsideCard(
    measure: HealthMeasure,
    page: HealthValuePage,
    today: LocalDate,
    onOpenDay: (LocalDate) -> Unit,
) {
    if (page.outside.isEmpty() && page.latest?.normal == null) return
    val isSleep = measure == HealthMeasure.SLEEP
    val least = page.latest?.normal?.low
    HuginCard {
        val days = page.daysOutside.toInt()
        CardTitle(
            if (isSleep && least != null)
                stringResource(R.string.health_under, measure.ends()(least))
            else stringResource(R.string.health_outside),
            if (page.outside.size < 2) null
            else
                pluralStringResource(
                    if (isSleep) R.plurals.health_nights else R.plurals.mood_days,
                    days,
                    days,
                ),
        )
        if (page.outside.isEmpty()) NoneText(stringResource(R.string.health_none_outside))
        page.outside.forEach { time ->
            TimeOutside(time, isSleep, today) { onOpenDay(time.first) }
        }
    }
}

@Composable
private fun TimeOutside(
    time: HealthTimeOutside,
    isSleep: Boolean,
    today: LocalDate,
    onClick: () -> Unit,
) {
    val days = time.days.toInt()
    val short = time.shortNights.toInt()
    val reasons =
        time.tags +
            listOfNotNull(
                time.load?.let { stringResource(it.loadText) },
                short
                    .takeIf { it > 0 }
                    ?.let { pluralStringResource(R.plurals.health_short_nights, it, it) },
            )
    Row(
        Modifier.fillMaxWidth()
            .clip(MaterialTheme.shapes.small)
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StartAndEnd(
            Modifier.weight(1f),
            end = {
                Text(
                    pluralStringResource(
                        when {
                            isSleep -> R.plurals.health_nights
                            time.side == HealthSide.LOW -> R.plurals.health_days_low
                            else -> R.plurals.health_days_high
                        },
                        days,
                        days,
                    ),
                    style = MaterialTheme.typography.labelLarge,
                )
            },
        ) {
            Text(range(time.first, time.last, today), style = MaterialTheme.typography.titleMedium)
            if (reasons.isNotEmpty()) Caption(reasons.joinToString())
        }
        Chevron()
    }
}

/** How the value was after days of rest, easy, hard and long ones. */
@Composable
private fun AfterCard(measure: HealthMeasure, after: List<HealthAfter>) {
    HuginCard {
        CardTitle(
            stringResource(R.string.health_morning_after),
            stringResource(R.string.health_last_three_months),
        )
        after.forEach {
            val mornings = it.mornings.toInt()
            val name = stringResource(it.effort.label)
            val about = pluralStringResource(R.plurals.health_mornings, mornings, mornings)
            val value = measure.text(it.average)
            RangeRow(name, about, it.gauge, value, listOf(name, value, about).joinToString())
        }
    }
}

@get:StringRes
private val HealthEffort.label: Int
    get() =
        when (this) {
            HealthEffort.REST -> R.string.health_rest_day
            HealthEffort.EASY -> R.string.health_easy_day
            HealthEffort.HARD -> R.string.health_hard_day
            HealthEffort.LONG -> R.string.health_long_day
        }
