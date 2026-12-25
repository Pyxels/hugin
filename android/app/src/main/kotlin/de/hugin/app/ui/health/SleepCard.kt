package de.hugin.app.ui.health

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.duration
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthCards
import de.hugin.bridge.SleepStages
import java.time.LocalDate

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
