package de.hugin.app.ui.weight

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Sparkline
import de.hugin.app.ui.theme.Palette
import de.hugin.bridge.PaceState
import de.hugin.bridge.WeightCard
import de.hugin.bridge.WeightPace

/**
 * Weight on Today with its pace, [card] null without entries. After a long pause it leads to the
 * scale.
 */
@Composable
fun WeightCard(
    card: WeightCard?,
    onClick: () -> Unit,
    onLogWeight: () -> Unit,
    modifier: Modifier = Modifier,
) {
    HuginCard(modifier, onClick) {
        CardLabel(R.drawable.ic_weight, stringResource(R.string.weight))
        if (card == null) {
            Text(
                stringResource(R.string.weight_none),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyLarge,
            )
        } else {
            Text(
                stringResource(R.string.weight_kg, card.trendKg),
                style = MaterialTheme.typography.headlineSmall,
            )
            Sparkline(card.sparkline)
            Pace(card.pace, onLogWeight)
        }
    }
}

/** Losing 0.25 kg a week, goal 0.4 kg */
@Composable
fun Pace(pace: WeightPace, onLogWeight: () -> Unit) {
    Column {
        Text(pace.state.text(), style = MaterialTheme.typography.labelLarge)
        pace.about()?.let { Caption(it) }
        if (pace.state == PaceState.Paused) LogWeight(onLogWeight)
    }
}
