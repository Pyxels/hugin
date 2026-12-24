package de.hugin.app.ui.health

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.duration
import de.hugin.app.ui.letter
import de.hugin.app.ui.long
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthCards
import de.hugin.bridge.Night
import de.hugin.bridge.SleepStages
import de.hugin.bridge.WeekNight
import java.time.LocalDate

/** The latest night and the week on Health. */
@Composable
fun SleepCard(cards: HealthCards, week: List<WeekNight>, today: LocalDate) {
    val night = cards.night
    HuginCard {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            CardLabel(R.drawable.ic_moon, stringResource(R.string.sleep), Modifier.weight(1f))
            night?.whenText(today)?.let { Caption(it) }
        }
        if (night == null) {
            NoneText(noneText(cards.hasFetchedSleep, R.string.sleep_none))
            return@HuginCard
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(
                duration(night.minutes),
                Modifier.alignByBaseline(),
                style = MaterialTheme.typography.displaySmall,
            )
            night.score?.let {
                Text(
                    stringResource(R.string.sleep_score, it.toInt()),
                    Modifier.alignByBaseline(),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
        night.napMinutes?.let { Caption(stringResource(R.string.sleep_nap, duration(it))) }
        night.stages.parts()?.let {
            StagesBar(it)
            StagesLegend(night.stages)
        }
        Week(week, shown = night.day)
    }
}

/** The latest night beside the weight on Today. */
@Composable
fun SmallSleepCard(
    cards: HealthCards,
    today: LocalDate,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val night = cards.night
    HuginCard(modifier, onClick) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            CardLabel(R.drawable.ic_moon, stringResource(R.string.sleep), Modifier.weight(1f))
            night?.score?.let {
                val description = stringResource(R.string.sleep_score, it.toInt())
                Text(
                    it.toString(),
                    Modifier.semantics { contentDescription = description },
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
        if (night == null) {
            NoneText(noneText(cards.hasFetchedSleep, R.string.sleep_none))
            return@HuginCard
        }
        Text(duration(night.minutes), style = MaterialTheme.typography.headlineSmall)
        night.stages.parts()?.let { StagesBar(it) }
        if (night.day != today) {
            Caption(night.day.named(today))
        } else {
            night.stages.deep?.let {
                Caption(stringResource(R.string.sleep_deep_short, duration(it)))
            }
            night.stages.rem?.let {
                Caption(stringResource(R.string.sleep_rem_short, duration(it)))
            }
        }
    }
}

/** 23:41 to 07:05, after its day unless it ended today; null when there is nothing to say. */
@Composable
private fun Night.whenText(today: LocalDate): String? {
    val from = times?.started?.short()
    val to = times?.ended?.short()
    return when {
        from == null || to == null -> if (day == today) null else day.named(today)
        day == today -> stringResource(R.string.sleep_times, from, to)
        else -> stringResource(R.string.sleep_day_times, day.named(today), from, to)
    }
}

private fun SleepStages.parts() =
    listOf(
            deep to Palette.sleepDeep,
            light to Palette.sleepLight,
            rem to Palette.sleepRem,
            awake to Palette.sleepAwake,
        )
        .map { (minutes, color) -> (minutes?.toDouble() ?: 0.0) to color }
        .takeIf { parts -> parts.any { it.first > 0 } }

@Composable
private fun StagesBar(parts: List<Pair<Double, Color>>) {
    val whole = parts.sumOf { it.first }
    SplitBar(
        parts.map { (minutes, color) -> minutes / whole to color },
        ChartMark.barLarge,
        Modifier.padding(vertical = Space.tight),
        corner = Radius.barEnd,
    )
}

@Composable
private fun StagesLegend(stages: SleepStages) {
    // Below each other when a name does not fit beside its time.
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.card)) {
        Column(Modifier.weight(1f)) {
            Stage(stringResource(R.string.sleep_deep), stages.deep, Palette.sleepDeep)
            Stage(stringResource(R.string.sleep_rem), stages.rem, Palette.sleepRem)
        }
        Column(Modifier.weight(1f)) {
            Stage(stringResource(R.string.sleep_light), stages.light, Palette.sleepLight)
            Stage(stringResource(R.string.sleep_awake), stages.awake, Palette.sleepAwake)
        }
    }
}

@Composable
private fun Stage(name: String, minutes: UInt?, color: Color) {
    Row(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(ChartMark.marker).background(color, CircleShape))
        Text(
            name,
            Modifier.weight(1f),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
        if (minutes == null) Dash(MaterialTheme.typography.labelLarge)
        else Text(duration(minutes), style = MaterialTheme.typography.labelLarge)
    }
}

/** A bar for each night with a mark at the sleep that was needed; [shown] is the night above. */
@Composable
private fun Week(week: List<WeekNight>, shown: LocalDate) {
    Row(Modifier.padding(top = Space.gap).fillMaxWidth()) {
        week.forEach { NightBar(it, isShown = it.day == shown) }
    }
    if (week.any { it.needed != null }) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            NeedMark(ChartMark.nightWidth)
            Caption(stringResource(R.string.sleep_needed))
        }
    }
}

@Composable
private fun RowScope.NightBar(night: WeekNight, isShown: Boolean) {
    val description = night.description()
    Column(
        Modifier.weight(1f).clearAndSetSemantics { contentDescription = description },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.height(ChartMark.night), contentAlignment = Alignment.BottomCenter) {
            night.asleep?.let {
                Box(
                    Modifier.width(ChartMark.nightWidth)
                        .fillMaxHeight(it.share.toFloat())
                        .background(
                            if (isShown) Palette.sleepDeep else Palette.sleepLight,
                            RoundedCornerShape(topStart = Radius.barEnd, topEnd = Radius.barEnd),
                        )
                )
            }
            night.needed?.let {
                // Wider than the bar and without a gap in it, so the bar's end stays whole.
                Box(Modifier.fillMaxHeight(it.share.toFloat())) { NeedMark(ChartMark.nightMark) }
            }
        }
        Text(
            night.day.dayOfWeek.letter(),
            color = if (isShown) Palette.text else Palette.muted,
            style =
                if (isShown) MaterialTheme.typography.labelLarge
                else MaterialTheme.typography.bodyMedium,
        )
    }
}

@Composable
private fun WeekNight.description(): String {
    val length = asleep?.let { duration(it.minutes) } ?: stringResource(R.string.health_no_data)
    val day = day.dayOfWeek.long()
    return needed?.let {
        stringResource(R.string.sleep_bar_needed, day, length, duration(it.minutes))
    } ?: stringResource(R.string.sleep_bar, day, length)
}

@Composable
private fun NeedMark(width: Dp) {
    Box(Modifier.width(width).height(ChartMark.line).background(Palette.text, CircleShape))
}
