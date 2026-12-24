package de.hugin.app.ui.health

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.HorizontalAlignmentLine
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.SmallSparkline
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthNumbers
import de.hugin.bridge.HealthTrend
import de.hugin.bridge.LatestNumber
import de.hugin.bridge.MoreHealthNumbers
import java.time.LocalDate

/** Steps, resting heart rate and Body Battery on Today. */
@Composable
fun NumbersCard(numbers: HealthNumbers, today: LocalDate, onClick: () -> Unit) {
    HuginCard(onClick = onClick) {
        Tiles(
            listOf(
                { Steps(numbers.steps, today) },
                { RestingHeartRate(numbers.restingHeartRate, today) },
                { Battery(numbers.bodyBattery, today) },
            )
        )
    }
}

/** All daily numbers on Health. */
@Composable
fun AllNumbersCard(numbers: HealthNumbers, more: MoreHealthNumbers, today: LocalDate) {
    HuginCard {
        Tiles(
            listOf(
                { RestingHeartRate(numbers.restingHeartRate, today) },
                {
                    Trend(
                        R.drawable.ic_pulse,
                        R.string.health_hrv,
                        R.string.health_unit_ms,
                        more.hrv,
                        today,
                    )
                },
                { Share(R.drawable.ic_stress, R.string.health_stress, more.stress, today) },
                { Battery(numbers.bodyBattery, today) },
                { Steps(numbers.steps, today) },
                {
                    Share(
                        R.drawable.ic_flame,
                        R.string.health_active,
                        more.activeKcal,
                        today,
                        unit = R.string.food_kcal_unit,
                        whole = R.string.health_average,
                    )
                },
            )
        )
    }
}

/** The top of the numbers, for those of a row to line up when a label takes two lines. */
private val NumberTop = HorizontalAlignmentLine(::minOf)

private fun Modifier.numberTop() = layout { measurable, constraints ->
    val placed = measurable.measure(constraints)
    layout(placed.width, placed.height, mapOf(NumberTop to 0)) { placed.place(0, 0) }
}

/** Three in a row, or two when large text leaves no room for the longest word in each. */
@Composable
private fun Tiles(tiles: List<@Composable RowScope.() -> Unit>) {
    val least = ChartMark.numberWidth * LocalDensity.current.fontScale
    BoxWithConstraints {
        val perRow = if (maxWidth >= least * 3 + Space.gap * 2) 3 else 2
        Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            tiles.chunked(perRow).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                    row.forEach { it() }
                    repeat(perRow - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun RowScope.Steps(steps: LatestNumber?, today: LocalDate) {
    Share(
        R.drawable.ic_steps,
        R.string.health_steps,
        steps,
        today,
        whole = R.string.health_of,
    )
}

@Composable
private fun RowScope.RestingHeartRate(trend: HealthTrend, today: LocalDate) {
    Trend(
        R.drawable.ic_heart,
        R.string.health_resting_hr,
        R.string.health_unit_bpm,
        trend,
        today,
    )
}

@Composable
private fun RowScope.Battery(battery: LatestNumber?, today: LocalDate) {
    Share(R.drawable.ic_battery, R.string.health_battery, battery, today)
}

/** A number over a bar for its share, which is left out when it is not known. [whole] names it. */
@Composable
private fun RowScope.Share(
    @DrawableRes icon: Int,
    @StringRes name: Int,
    number: LatestNumber?,
    today: LocalDate,
    @StringRes unit: Int? = null,
    @StringRes whole: Int? = null,
) {
    val against = whole?.let { text -> number?.whole?.let { stringResource(text, it.toInt()) } }
    Number(icon, name, unit, number, today, against) { number?.share?.let { ProgressBar(it) } }
}

/** A number over the line of its last seven days. */
@Composable
private fun RowScope.Trend(
    @DrawableRes icon: Int,
    @StringRes name: Int,
    @StringRes unit: Int,
    trend: HealthTrend,
    today: LocalDate,
) {
    Number(icon, name, unit, trend.latest, today, against = null) {
        if (trend.latest != null) SmallSparkline(trend)
    }
}

@Composable
private fun RowScope.Number(
    @DrawableRes icon: Int,
    @StringRes name: Int,
    @StringRes unit: Int?,
    number: LatestNumber?,
    today: LocalDate,
    against: String?,
    mark: @Composable () -> Unit,
) {
    Column(
        Modifier.weight(1f).alignBy(NumberTop).semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        CardLabel(icon, stringResource(name))
        if (number == null) {
            Dash(MaterialTheme.typography.titleLarge, Modifier.numberTop())
            return@Column
        }
        Row(
            Modifier.numberTop(),
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
        ) {
            Text(
                stringResource(R.string.health_number, number.value.toInt()),
                Modifier.alignByBaseline(),
                style = MaterialTheme.typography.titleLarge,
            )
            unit?.let {
                Text(
                    stringResource(it),
                    Modifier.alignByBaseline(),
                    color = Palette.muted,
                    maxLines = 1,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
        mark()
        // Short, for both to fit, and always there, for the tiles to keep their height.
        val day = number.day.dayOfWeek.short().takeIf { number.day != today }
        Caption(
            if (day != null && against != null) {
                stringResource(R.string.health_day_and, day, against)
            } else {
                day ?: against.orEmpty()
            }
        )
    }
}

/** Stands for a value Garmin does not have. */
@Composable
fun Dash(style: TextStyle, modifier: Modifier = Modifier) {
    val description = stringResource(R.string.health_no_data)
    Text(
        stringResource(R.string.health_dash),
        modifier.semantics { contentDescription = description },
        color = Palette.muted,
        style = style,
    )
}
