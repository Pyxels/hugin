package de.hugin.app.ui.health

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.rememberTextMeasurer
import de.hugin.app.R
import de.hugin.app.ui.coach.rows
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.BandChart
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.CardTitle
import de.hugin.app.ui.components.ChartAxis
import de.hugin.app.ui.components.DotStrip
import de.hugin.app.ui.components.GaugeBar
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.RangeRow
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.inBand
import de.hugin.app.ui.components.scaleWidth
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.long
import de.hugin.app.ui.plan.inside
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthJudged
import de.hugin.bridge.HealthMain
import de.hugin.bridge.HealthMeasure
import de.hugin.bridge.HealthRow
import de.hugin.bridge.HealthValues
import java.time.LocalDate

/** This morning against what is normal: what is outside with its history, the rest in one line. */
@Composable
fun ValuesCard(
    main: HealthMain,
    /** The values that the training card has said already. */
    named: Set<HealthMeasure>,
    today: LocalDate,
    onOpen: (HealthMeasure, LocalDate) -> Unit,
) {
    HuginCard {
        when (val values = main.values) {
            is HealthValues.Open -> {
                CardTitle(
                    if (main.day == today) stringResource(R.string.health_this_morning)
                    else main.day.named(today),
                    stringResource(R.string.health_with_normal),
                )
                values.rows.forEach { row ->
                    MeasureRow(row, hasIcon = true, isOld = row.day != today) {
                        onOpen(row.measure, row.day)
                    }
                }
            }
            is HealthValues.Learning -> Learning(values, today, onOpen)
            is HealthValues.NotWorn -> NotWorn(values, today, onOpen)
            is HealthValues.Judged -> Judged(main.day, values, named, today, onOpen)
        }
    }
}

/** A value with its name, its normal range and where it lies on that. */
@Composable
fun MeasureRow(
    judged: HealthJudged,
    hasIcon: Boolean = false,
    isOld: Boolean = false,
    onClick: (() -> Unit)? = null,
) {
    RangeRow(
        stringResource(judged.measure.label),
        judged.normal?.let { judged.measure.text(it) },
        judged.gauge,
        judged.value?.let { judged.measure.text(it) },
        judged.spoken(),
        isOld = isOld,
        onClick = onClick,
        lead =
            if (!hasIcon) null
            else {
                {
                    Icon(
                        painterResource(judged.measure.icon),
                        contentDescription = null,
                        Modifier.size(IconSize.small),
                        tint = Palette.muted,
                    )
                }
            },
    )
}

@Composable
private fun Judged(
    day: LocalDate,
    values: HealthValues.Judged,
    named: Set<HealthMeasure>,
    today: LocalDate,
    onOpen: (HealthMeasure, LocalDate) -> Unit,
) {
    val isYesterday = day == today.minusDays(1)
    if (values.outside.isEmpty()) {
        CardTitle(
            stringResource(
                if (isYesterday) R.string.health_yesterday_normal else R.string.health_all_normal
            ),
            when {
                day == today -> stringResource(R.string.health_this_morning)
                isYesterday -> day.dayOfWeek.long()
                else -> day.named(today)
            },
        )
    } else {
        CardTitle(
            stringResource(R.string.health_outside),
            if (day == today) null else day.named(today),
        )
        values.outside.forEachIndexed { index, row ->
            OutsideRow(
                row,
                isNamed = row.judged.measure in named,
                since = values.began,
                hasDays = index == values.outside.lastIndex,
                today,
            ) {
                onOpen(row.judged.measure, row.judged.day)
            }
        }
        if (values.inside.isEmpty()) return
        HorizontalDivider(Modifier.padding(vertical = Space.tight), color = Palette.track)
        Label(stringResource(R.string.health_in_normal))
    }
    Tiles(values.inside, today, onOpen) { GaugeBar(it.gauge, isOld = it.day != today) }
}

/** For how long a value is outside and how far, beside its last two weeks. */
@Composable
private fun OutsideRow(
    row: HealthRow,
    isNamed: Boolean,
    since: LocalDate?,
    hasDays: Boolean,
    today: LocalDate,
    onClick: () -> Unit,
) {
    val judged = row.judged
    val measure = judged.measure
    val off = judged.offText()
    TextAndChart(
        listOfNotNull(judged.spoken(), off).joinToString(),
        onClick,
        text = {
            // The factor of the load stands below, wherever else it is said.
            val value = judged.value?.takeIf { !isNamed && measure != HealthMeasure.LOAD }
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                CardLabel(measure.icon, stringResource(measure.label))
                value?.let {
                    Text(measure.text(it), style = MaterialTheme.typography.labelLarge)
                }
            }
            judged.streak?.let { Text(it.text(), style = MaterialTheme.typography.titleLarge) }
            off?.let { Caption(it) }
        },
    ) {
        RowChart(row, isOld = judged.day != today, since)
        if (hasDays) {
            val points = row.points
            ChartAxis(
                points.size,
                listOf(
                    0 to
                        if (points.last().day == today) stringResource(R.string.health_two_weeks)
                        else points.first().day.dayAndMonth(),
                    points.lastIndex to points.last().day.atEnd(today),
                ),
                end = scaleWidth(),
            )
        }
    }
}

/** The last two weeks of a value over their normal range. */
@Composable
fun RowChart(row: HealthRow, isOld: Boolean = false, since: LocalDate? = null) {
    BandChart(
        row.points.map { it.inBand() },
        row.scale ?: return,
        ChartMark.row,
        isOld = isOld,
        end = row.judged.measure.ends(),
        since = since?.let { day -> row.points.indexOfFirst { it.day == day } }?.takeIf { it >= 0 },
    )
}

/** The first nights, on which nothing is normal or unusual yet. */
@Composable
private fun Learning(
    values: HealthValues.Learning,
    today: LocalDate,
    onOpen: (HealthMeasure, LocalDate) -> Unit,
) {
    val nights = values.nights.toString()
    CardTitle(
        stringResource(R.string.health_learning),
        stringResource(R.string.health_of_nights, nights, values.of.toString()),
    )
    ProgressBar(
        values.nights.toDouble() / values.of.toDouble(),
        height = ChartMark.barLarge,
    )
    About(stringResource(R.string.health_learning_about))
    Tiles(values.rows.map { it.judged }, today, onOpen) { judged ->
        val row = values.rows.first { it.judged == judged }
        val scale = row.scale
        DotStrip(
            if (scale == null) emptyList()
            else
                row.points
                    .mapNotNull { it.value }
                    .map {
                        val span = scale.high - scale.low
                        if (span > 0) (it - scale.low) / span else HALF
                    }
        )
    }
}

private const val HALF = 0.5

/** Dashes, and how the last morning with a night was. */
@Composable
private fun NotWorn(
    values: HealthValues.NotWorn,
    today: LocalDate,
    onOpen: (HealthMeasure, LocalDate) -> Unit,
) {
    CardTitle(
        stringResource(R.string.night_missing_past),
        stringResource(R.string.health_not_worn),
    )
    About(stringResource(R.string.health_no_signal))
    Tiles(values.rows, today, onOpen = null) { GaugeBar(null) }
    val before = values.before ?: return
    HorizontalDivider(Modifier.padding(vertical = Space.tight), color = Palette.track)
    val outside = before.outside
    StartAndEnd(
        Modifier.fillMaxWidth()
            .clip(RoundedCornerShape(Radius.barEnd))
            .clickable(role = Role.Button) {
                onOpen(outside.firstOrNull()?.measure ?: HealthMeasure.SLEEP, before.day)
            }
            .heightIn(min = Space.touchTarget),
        end = {
            Text(
                if (outside.isEmpty()) stringResource(R.string.health_all_normal_inside)
                else outside.map { it.text() }.joinToString(),
                style = MaterialTheme.typography.labelLarge,
            )
        },
    ) {
        About(stringResource(R.string.health_up_to, before.day.named(today)))
    }
}

/**
 * Four values in a row where their words fit, else two, and in large type below each other. A tap
 * goes to [onOpen], [mark] stands below the number.
 */
@Composable
private fun Tiles(
    values: List<HealthJudged>,
    today: LocalDate,
    onOpen: ((HealthMeasure, LocalDate) -> Unit)?,
    mark: @Composable (HealthJudged) -> Unit,
) {
    val onClick = { judged: HealthJudged -> onOpen?.let { { it(judged.measure, judged.day) } } }
    if (isLargeFont()) {
        values.forEach { MeasureRow(it, isOld = it.day != today, onClick = onClick(it)) }
        return
    }
    val measurer = rememberTextMeasurer()
    val caption = MaterialTheme.typography.bodySmall
    val number = MaterialTheme.typography.titleLarge
    val widest = values.maxOfOrNull { judged ->
        val measure = judged.measure
        maxOf(
            measurer.measure(stringResource(measure.label), caption).size.width,
            judged.value?.let { measurer.measure(measure.text(it), number).size.width } ?: 0,
            judged.normal
                ?.let { measure.text(it) }
                ?.let { measurer.measure(it, caption).size.width } ?: 0,
        )
    }
    val needed = with(LocalDensity.current) { (widest ?: return).toDp() }
    BoxWithConstraints(Modifier.padding(top = Space.tight)) {
        val perRow = if (maxWidth >= (needed + Space.gap) * IN_ROW - Space.gap) IN_ROW else 2
        Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            values.chunked(perRow).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                    row.forEach { Tile(it, today, onClick(it), mark) }
                    repeat(perRow - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

private const val IN_ROW = 4

@Composable
private fun RowScope.Tile(
    judged: HealthJudged,
    today: LocalDate,
    onClick: (() -> Unit)?,
    mark: @Composable (HealthJudged) -> Unit,
) {
    val spoken = judged.spoken()
    val value = judged.value
    val button =
        if (onClick == null) Modifier
        else
            Modifier.clip(RoundedCornerShape(Radius.barEnd))
                .clickable(role = Role.Button, onClick = onClick)
    Column(
        Modifier.weight(1f).then(button).clearAndSetSemantics { contentDescription = spoken },
        verticalArrangement = Arrangement.spacedBy(ChartMark.line),
    ) {
        Caption(stringResource(judged.measure.label))
        Text(
            value?.let { judged.measure.text(it) } ?: stringResource(R.string.health_dash),
            color = if (value == null || judged.day != today) Palette.muted else Palette.text,
            style = MaterialTheme.typography.titleLarge,
        )
        mark(judged)
        judged.normal?.let { judged.measure.text(it) }?.let { Caption(it) }
    }
}
