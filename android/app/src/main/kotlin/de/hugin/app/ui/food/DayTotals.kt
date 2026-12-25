package de.hugin.app.ui.food

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.inside
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodPart
import de.hugin.bridge.FoodScreen
import de.hugin.bridge.PlanWorkout
import de.hugin.bridge.WeekSoFar
import kotlin.math.abs

/**
 * The totals of a day against its target, or without one only what was eaten. A tap shows fibre,
 * sugar and salt too.
 */
@Composable
fun DayTotalsCard(
    day: FoodScreen,
    showsAll: Boolean,
    onShowAll: (Boolean) -> Unit,
    onOpenTraining: () -> Unit,
    onOpenWeek: () -> Unit,
) {
    val balance = day.balance
    HuginCard(onClick = { onShowAll(!showsAll) }) {
        if (balance == null) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                BigKcal(
                    day.totals.kcal,
                    stringResource(R.string.food_kcal_eaten),
                    Modifier.weight(1f),
                )
                MoreArrow(showsAll)
            }
            MacroBar(day.totals.shares, height = ChartMark.barLarge)
        } else {
            Row(verticalAlignment = Alignment.CenterVertically) {
                FlowRow(
                    Modifier.weight(1f).padding(end = Space.tight),
                    horizontalArrangement = ApartWithGap,
                    itemVerticalAlignment = Alignment.CenterVertically,
                ) {
                    DayKcal(balance.kcal, isPast = !day.isToday)
                    if (!isLargeFont()) KcalOf(balance.kcal, isPast = !day.isToday)
                }
                MoreArrow(showsAll)
            }
            TargetBar(balance.kcal.bar, height = ChartMark.barLarge)
        }
        Column {
            Appearing(balance?.kcal?.leftAfter, above = Space.tight) {
                Text(afterPlateText(it), style = MaterialTheme.typography.labelLarge)
            }
            Appearing(day.training.takeIf { it != 0 }) {
                TrainingRow(it, day.trainingWorkout, onOpenTraining)
            }
        }
        Column {
            if (balance == null) {
                MacroGrams(day.totals.protein, day.totals.carbs, day.totals.fat)
            } else MacroTargets(balance, isPast = !day.isToday)
            Appearing(showsAll, above = Space.tight) {
                if (balance != null && isLargeFont()) KcalOf(balance.kcal, isPast = !day.isToday)
                MoreValues(day.totals)
            }
        }
        Column { Appearing(day.weekSoFar) { WeekSoFarRow(it, onOpenWeek) } }
    }
}

/** 620 kcal left or 120 kcal over, on a past day what was eaten. */
@Composable
fun DayKcal(part: FoodPart, isPast: Boolean) {
    if (isPast) BigKcal(part.eaten, stringResource(R.string.food_kcal_eaten))
    else {
        BigKcal(
            abs(part.left).toDouble(),
            stringResource(
                if (part.left < 0) R.string.target_kcal_over else R.string.target_kcal_left
            ),
        )
    }
}

/** 1,490 of 2,110, on a past day what was left of it. */
@Composable
private fun KcalOf(part: FoodPart, isPast: Boolean) {
    val target = part.target.toDouble()
    Caption(
        if (isPast) stringResource(R.string.food_target, target)
        else stringResource(R.string.food_eaten_of, part.eaten, target)
    )
}

@Composable
private fun BigKcal(kcal: Double, unit: String, modifier: Modifier = Modifier) {
    Row(
        modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        Text(
            stringResource(R.string.food_kcal_number, kcal),
            Modifier.alignByBaseline(),
            style = MaterialTheme.typography.headlineMedium,
        )
        Text(
            unit,
            Modifier.alignByBaseline(),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}

/** +620 kcal for the long run */
@Composable
fun trainingText(kcal: Int, workout: PlanWorkout?): String =
    when {
        workout == null -> stringResource(R.string.training_for_week, kcal.toDouble())
        workout.race != null ->
            stringResource(R.string.training_for_race, kcal.toDouble(), workout.inside())
        else -> stringResource(R.string.training_for, kcal.toDouble(), workout.inside())
    }

/** What training adds to the target; a tap opens that day of the plan. */
@Composable
private fun TrainingRow(kcal: Int, workout: PlanWorkout?, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget),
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
            trainingText(kcal, workout),
            Modifier.weight(1f),
            style = MaterialTheme.typography.bodyMedium,
        )
        Chevron()
    }
}

/** 82 kcal a day over this week. Tomorrow stays 2,730. */
@Composable
private fun WeekSoFarRow(week: WeekSoFar, onClick: () -> Unit) {
    HorizontalDivider(Modifier.padding(top = Space.tight), color = Palette.track)
    Row(
        Modifier.fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(top = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val soFar =
            when {
                week.over > 0 -> stringResource(R.string.food_week_over, week.over.toDouble())
                week.over < 0 -> stringResource(R.string.food_week_under, -week.over.toDouble())
                else -> stringResource(R.string.food_week_even)
            }
        val tomorrow =
            week.tomorrow?.let { stringResource(R.string.food_week_tomorrow, it.toDouble()) }
        Text(
            listOfNotNull(soFar, tomorrow).joinToString(" "),
            Modifier.weight(1f),
            style = MaterialTheme.typography.bodyMedium,
        )
        Chevron()
    }
}
