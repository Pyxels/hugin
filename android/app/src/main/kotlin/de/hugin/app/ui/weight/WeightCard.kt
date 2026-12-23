package de.hugin.app.ui.weight

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Sparkline
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import java.time.LocalDate
import kotlin.math.abs

/** Weight on Today. */
@Composable
fun WeightCard(core: Core, today: LocalDate, onClick: () -> Unit) {
    val loaded = core.query(today) { it.weightCard(today) } ?: return
    HuginCard(onClick = onClick) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painterResource(R.drawable.ic_weight),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.muted,
            )
            Text(
                stringResource(R.string.weight_trend),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        val card = loaded.value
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
            card.weeklyChangeKg?.let { WeeklyChange(it) }
        }
    }
}

@Composable
fun WeeklyChange(kg: Double) {
    val (direction, degrees) =
        when {
            kg > 0 -> R.string.weight_change_up to 180f
            kg < 0 -> R.string.weight_change_down to 0f
            else -> R.string.weight_change_steady to -90f
        }
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(R.drawable.ic_arrow_down),
            stringResource(direction),
            Modifier.size(IconSize.inline).rotate(degrees),
            tint = Palette.muted,
        )
        Text(
            stringResource(R.string.weight_change, abs(kg)),
            color = Palette.muted,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}
