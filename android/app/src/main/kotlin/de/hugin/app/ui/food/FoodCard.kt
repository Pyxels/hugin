package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodSum
import de.hugin.bridge.FoodTotals

/** The food of the day on Today, [totals] null when nothing is logged. */
@Composable
fun FoodCard(totals: FoodTotals?, onClick: () -> Unit) {
    HuginCard(onClick = onClick) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painterResource(R.drawable.ic_food),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.muted,
            )
            Text(
                stringResource(R.string.food),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        if (totals == null) {
            Text(
                stringResource(R.string.food_none_today),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyLarge,
            )
        } else {
            Kcal(totals.kcal)
            MacroBar(totals.shares, height = ChartMark.barLarge)
            MacroGrams(totals.protein, totals.carbs, totals.fat)
        }
    }
}

/** The totals of a day on the Food screen. A tap shows fibre, sugar and salt too. */
@Composable
fun TotalsCard(totals: FoodTotals) {
    var showsAll by rememberSaveable { mutableStateOf(false) }
    HuginCard(onClick = { showsAll = !showsAll }) {
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Kcal(totals.kcal)
            Icon(
                painterResource(R.drawable.ic_chevron_down),
                stringResource(
                    if (showsAll) R.string.food_fewer_values else R.string.food_more_values
                ),
                Modifier.size(IconSize.large).rotate(if (showsAll) 180f else 0f),
                tint = Palette.muted,
            )
        }
        MacroBar(totals.shares, height = ChartMark.barLarge)
        MacroGrams(totals.protein, totals.carbs, totals.fat)
        if (showsAll) {
            val sums =
                listOf(
                    R.string.food_fibre to totals.fibre,
                    R.string.food_sugar to totals.sugar,
                    R.string.food_salt to totals.salt,
                )
            sums.forEach { (name, sum) -> SumRow(stringResource(name), sum) }
            if (sums.any { (_, sum) -> !sum.isComplete }) {
                Text(
                    stringResource(R.string.food_incomplete_about),
                    color = Palette.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}

@Composable
private fun Kcal(kcal: Double) {
    Row(
        Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        Text(
            stringResource(R.string.food_kcal_number, kcal),
            Modifier.alignByBaseline(),
            style = MaterialTheme.typography.headlineMedium,
        )
        Text(
            stringResource(R.string.food_kcal_unit),
            Modifier.alignByBaseline(),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}

@Composable
private fun SumRow(name: String, sum: FoodSum) {
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(name, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        if (!sum.isComplete) {
            Text(
                stringResource(R.string.food_incomplete),
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        Text(
            stringResource(R.string.food_grams, sum.grams),
            style = MaterialTheme.typography.labelLarge,
        )
    }
}
