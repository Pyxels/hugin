package de.hugin.app.ui.today

import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import de.hugin.app.FoodLogger
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.QuietButton
import de.hugin.app.ui.components.movingShare
import de.hugin.app.ui.food.FoodNowRow
import de.hugin.app.ui.food.MacroBar
import de.hugin.app.ui.food.MacroGrams
import de.hugin.app.ui.food.MacroLeft
import de.hugin.app.ui.food.TargetBar
import de.hugin.app.ui.food.afterPlateText
import de.hugin.app.ui.food.trainingText
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodBalance
import de.hugin.bridge.FoodNow
import de.hugin.bridge.FoodPart
import java.time.LocalDate
import kotlin.math.abs

/** The food of today, and the plate or the last meal to eat again. */
@Composable
fun FoodCard(
    food: FoodNow,
    logger: FoodLogger,
    today: LocalDate,
    onOpen: () -> Unit,
    onOpenPlate: () -> Unit,
    onSetGoal: () -> Unit,
) {
    val balance = food.balance
    HuginCard(onClick = onOpen) {
        if (balance == null) {
            Eaten(food)
            QuietButton(stringResource(R.string.target_set_goal), onSetGoal)
        } else {
            Column {
                Appearing(food.training.takeIf { it != 0 }, below = Space.tight) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(Space.tight),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            painterResource(R.drawable.ic_flame),
                            contentDescription = null,
                            Modifier.size(IconSize.small),
                            tint = Palette.accent,
                        )
                        Text(
                            trainingText(it, food.trainingWorkout),
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                }
                Progress(balance)
            }
        }
        if (food.plate != null || food.offer != null) {
            if (food.plate == null) {
                HorizontalDivider(Modifier.padding(top = Space.tight), color = Palette.track)
            }
            FoodNowRow(food, logger, today, onOpenPlate)
        }
    }
}

@Composable
private fun Eaten(food: FoodNow) {
    CardLabel(R.drawable.ic_food, stringResource(R.string.food))
    val totals = food.totals
    if (totals.kcal == 0.0) {
        Text(
            stringResource(R.string.food_none_today),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyLarge,
        )
        return
    }
    Text(
        stringResource(R.string.food_kcal, totals.kcal),
        style = MaterialTheme.typography.headlineMedium,
    )
    MacroBar(totals.shares, height = ChartMark.barLarge)
    MacroGrams(totals.protein, totals.carbs, totals.fat)
}

/** What is left of today as a ring, and the macros as bars. */
@Composable
private fun Progress(balance: FoodBalance) {
    // The ring grows with the number in it. When that leaves no room beside it, the bars go below.
    val ring = ChartMark.ringLarge * LocalDensity.current.fontScale.coerceAtLeast(1f)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (maxWidth >= ring * 2 + Space.card) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.card),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Ring(balance.kcal, ring)
                Macros(balance, Modifier.weight(1f))
            }
        } else {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                Ring(balance.kcal, ring)
                Macros(balance)
            }
        }
    }
}

/** Full at the target. What goes beyond it is a thin line inside, that the plate continues. */
@Composable
private fun Ring(kcal: FoodPart, size: Dp) {
    val bar = kcal.bar
    val eaten = movingShare(bar.eaten / bar.target)
    val plate = movingShare(bar.plate / bar.target)
    val over = movingShare(bar.over / bar.target)
    val plateOver = movingShare(bar.plateOver / bar.target)
    Box(Modifier.size(size), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val line = ChartMark.barLarge.toPx()
            val thin = ChartMark.barSmall.toPx()
            drawArc(Palette.track, 0f, 1f, 0f, line)
            // Below the eaten part, whose round end stays whole.
            drawArc(Palette.accentSoft, eaten.value, plate.value, 0f, line)
            drawArc(Palette.accent, 0f, eaten.value, 0f, line)
            val inside = line + ChartMark.segmentGap.toPx()
            drawArc(Palette.overSoft, over.value, plateOver.value, inside, thin)
            drawArc(Palette.outline, 0f, over.value, inside, thin)
        }
        Column(
            Modifier.semantics(mergeDescendants = true) {},
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                stringResource(R.string.food_kcal_number, abs(kcal.left).toDouble()),
                style = MaterialTheme.typography.headlineMedium,
            )
            Caption(
                stringResource(
                    if (kcal.left < 0) R.string.target_kcal_over else R.string.target_kcal_left
                )
            )
            kcal.leftAfter?.let {
                Caption(
                    afterPlateText(it),
                    Modifier.padding(horizontal = Space.gap),
                    textAlign = TextAlign.Center,
                )
            }
        }
    }
}

/** A part of a ring from the share [start] on, [inset] from its edge. */
private fun DrawScope.drawArc(
    color: Color,
    start: Float,
    share: Float,
    inset: Float,
    line: Float,
) {
    // A round end would show as a dot when there is nothing.
    if (share <= 0) return
    val corner = inset + line / 2
    drawArc(
        color,
        360 * start - 90,
        360 * share.coerceAtMost(1f),
        useCenter = false,
        Offset(corner, corner),
        Size(size.width - corner * 2, size.height - corner * 2),
        style = Stroke(line, cap = StrokeCap.Round),
    )
}

@Composable
private fun Macros(balance: FoodBalance, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Space.gap)) {
        Macro(R.string.food_protein, balance.protein, Palette.protein, Palette.proteinSoft)
        Macro(R.string.food_carbs, balance.carbs, Palette.carbs, Palette.carbsSoft)
        Macro(R.string.food_fat, balance.fat, Palette.fat, Palette.fatSoft)
    }
}

@Composable
private fun Macro(@StringRes name: Int, part: FoodPart, color: Color, soft: Color) {
    Column(
        Modifier.semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(ChartMark.dotGap),
    ) {
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(stringResource(name), style = MaterialTheme.typography.bodyMedium)
            MacroLeft(part)
        }
        TargetBar(part.bar, color = color, soft = soft)
    }
}
