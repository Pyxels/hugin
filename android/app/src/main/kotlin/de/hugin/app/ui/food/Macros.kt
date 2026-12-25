package de.hugin.app.ui.food

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodBalance
import de.hugin.bridge.FoodBar
import de.hugin.bridge.FoodPart
import de.hugin.bridge.MacroShares
import kotlin.math.abs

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
object ApartWithGap : Arrangement.Horizontal by Arrangement.SpaceBetween {
    override val spacing = Space.gap
}

/** The grams behind a [MacroBar], beside their colours. */
@Composable
fun MacroGrams(protein: Double, carbs: Double, fat: Double) {
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = ApartWithGap,
        maxItemsInEachRow = if (isLargeFont()) 1 else Int.MAX_VALUE,
    ) {
        Grams(protein, R.string.food_legend_protein, Palette.protein)
        Grams(carbs, R.string.food_legend_carbs, Palette.carbs)
        Grams(fat, R.string.food_legend_fat, Palette.fat)
    }
}

@Composable
private fun Grams(grams: Double, @StringRes name: Int, color: Color) {
    Row(
        Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Dot(color)
        Text(
            stringResource(R.string.food_grams_whole, grams),
            style = MaterialTheme.typography.labelLarge,
        )
        Text(
            stringResource(name),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}

/**
 * What is eaten against a target, what is on the plate in the [soft] tone, and grey what goes
 * beyond the target, which then has a tick. The numbers stand beside it.
 */
@Composable
fun TargetBar(
    bar: FoodBar,
    modifier: Modifier = Modifier,
    color: Color = Palette.accent,
    soft: Color = Palette.accentSoft,
    height: Dp = ChartMark.bar,
) {
    SplitBar(
        listOf(
            bar.eaten to color,
            bar.plate to soft,
            bar.over to Palette.outline,
            bar.plateOver to Palette.overSoft,
        ),
        height,
        modifier,
        mark = bar.target.takeIf { it < 1 },
    )
}

/** Protein, carbs and fat against their targets: beside each other, in large type below. */
@Composable
fun MacroTargets(balance: FoodBalance, isPast: Boolean) {
    val macros =
        listOf<@Composable (Modifier) -> Unit>(
            {
                MacroTarget(
                    R.string.food_protein,
                    balance.protein,
                    isPast,
                    Palette.protein,
                    Palette.proteinSoft,
                    it,
                )
            },
            {
                MacroTarget(
                    R.string.food_carbs,
                    balance.carbs,
                    isPast,
                    Palette.carbs,
                    Palette.carbsSoft,
                    it,
                )
            },
            {
                MacroTarget(
                    R.string.food_fat,
                    balance.fat,
                    isPast,
                    Palette.fat,
                    Palette.fatSoft,
                    it,
                )
            },
        )
    if (isLargeFont()) {
        Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            macros.forEach { it(Modifier) }
        }
    } else {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.card)) {
            macros.forEach { it(Modifier.weight(1f)) }
        }
    }
}

@Composable
private fun MacroTarget(
    @StringRes name: Int,
    part: FoodPart,
    isPast: Boolean,
    color: Color,
    soft: Color,
    modifier: Modifier,
) {
    Column(
        modifier.semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(ChartMark.dotGap),
    ) {
        LegendEntry(name, color)
        MacroLeft(part, isPast)
        TargetBar(part.bar, color = color, soft = soft)
        part.leftAfter?.let {
            Text(
                leftText(it, R.string.food_grams_after),
                style = MaterialTheme.typography.labelLarge,
            )
        }
    }
}

/** 45 g left or 7 g over, on a past day 38 g of 144 g */
@Composable
fun MacroLeft(part: FoodPart, isPast: Boolean = false) {
    Row(horizontalArrangement = Arrangement.spacedBy(ChartMark.dotGap)) {
        Text(
            stringResource(
                R.string.food_grams_whole,
                if (isPast) part.eaten else abs(part.left).toDouble(),
            ),
            Modifier.alignByBaseline(),
            style = MaterialTheme.typography.titleMedium,
        )
        Text(
            when {
                isPast -> stringResource(R.string.food_grams_of, part.target.toDouble())
                part.left < 0 -> stringResource(R.string.food_over)
                else -> stringResource(R.string.food_left)
            },
            Modifier.alignByBaseline(),
            color = Palette.muted,
            style = MaterialTheme.typography.bodySmall,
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
