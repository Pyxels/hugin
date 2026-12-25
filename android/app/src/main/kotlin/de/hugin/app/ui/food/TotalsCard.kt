package de.hugin.app.ui.food

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodSum
import de.hugin.bridge.FoodTotals

/**
 * The totals of a recipe, an entry of one or several foods. A tap shows fibre, sugar and salt too.
 * [header] says what they are for.
 */
@Composable
fun TotalsCard(
    totals: FoodTotals,
    footer: @Composable () -> Unit = {},
    header: @Composable () -> Unit = {},
) {
    var showsAll by rememberSaveable { mutableStateOf(false) }
    HuginCard(onClick = { showsAll = !showsAll }) {
        header()
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Kcal(totals.kcal)
            MoreArrow(showsAll)
        }
        MacroBar(totals.shares, height = ChartMark.barLarge)
        Column {
            MacroGrams(totals.protein, totals.carbs, totals.fat)
            Appearing(showsAll, above = Space.tight) { MoreValues(totals) }
        }
        footer()
    }
}

@Composable
fun MoreArrow(showsAll: Boolean) {
    val turn = animateFloatAsState(if (showsAll) 180f else 0f, Motion.change(), label = "arrow")
    Icon(
        painterResource(R.drawable.ic_chevron_down),
        stringResource(if (showsAll) R.string.food_fewer_values else R.string.food_more_values),
        Modifier.size(IconSize.large).graphicsLayer { rotationZ = turn.value },
        tint = Palette.muted,
    )
}

@Composable
fun MoreValues(totals: FoodTotals) {
    val sums =
        listOf(
            R.string.food_fibre to totals.fibre,
            R.string.food_sugar to totals.sugar,
            R.string.food_salt to totals.salt,
        )
    Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
        HorizontalDivider(color = Palette.track)
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = ApartWithGap) {
            sums.forEach { (name, sum) -> Sum(stringResource(name), sum) }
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
private fun Sum(name: String, sum: FoodSum) {
    Row(
        Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(name, color = Palette.muted, style = MaterialTheme.typography.bodyMedium)
        val grams = sum.grams
        if (grams == null) {
            Text(
                stringResource(R.string.food_value_unknown),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
        } else {
            Text(
                stringResource(
                    if (sum.isComplete) R.string.food_grams else R.string.food_grams_at_least,
                    grams,
                ),
                style = MaterialTheme.typography.labelLarge,
            )
        }
    }
}
