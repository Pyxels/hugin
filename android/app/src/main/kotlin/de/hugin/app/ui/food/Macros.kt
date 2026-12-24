package de.hugin.app.ui.food

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import de.hugin.app.R
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.MacroShares

/** Protein, carbs and fat as parts of one bar, or its empty track for a food without any. */
@Composable
fun MacroBar(shares: MacroShares, modifier: Modifier = Modifier, height: Dp = ChartMark.bar) {
    SplitBar(
        listOf(
            shares.protein to Palette.protein,
            shares.carbs to Palette.carbs,
            shares.fat to Palette.fat,
        ),
        height,
        modifier,
    )
}

/** As far apart as there is room, and never closer than the gap: what does not fit wraps. */
private object ApartWithGap : Arrangement.Horizontal by Arrangement.SpaceBetween {
    override val spacing = Space.gap
}

/** The grams behind a [MacroBar], beside their colours. */
@Composable
fun MacroGrams(protein: Double, carbs: Double, fat: Double) {
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = ApartWithGap) {
        Grams(protein, R.string.food_protein_grams, Palette.protein)
        Grams(carbs, R.string.food_carbs_grams, Palette.carbs)
        Grams(fat, R.string.food_fat_grams, Palette.fat)
    }
}

@Composable
private fun Grams(grams: Double, @StringRes unit: Int, color: Color) {
    Row(
        Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Dot(color)
        Text(
            stringResource(R.string.food_grams_number, grams),
            style = MaterialTheme.typography.labelLarge,
        )
        Text(
            stringResource(unit),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}

/** Which colour of a [MacroBar] is what. */
@Composable
fun MacroLegend() {
    Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
        LegendEntry(R.string.food_legend_protein, Palette.protein)
        LegendEntry(R.string.food_legend_carbs, Palette.carbs)
        LegendEntry(R.string.food_legend_fat, Palette.fat)
    }
}

@Composable
private fun LegendEntry(@StringRes name: Int, color: Color) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Dot(color)
        Text(
            stringResource(name),
            color = Palette.muted,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

@Composable
private fun Dot(color: Color) {
    Box(Modifier.size(ChartMark.marker).background(color, CircleShape))
}
