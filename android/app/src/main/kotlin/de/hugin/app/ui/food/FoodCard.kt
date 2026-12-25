package de.hugin.app.ui.food

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.inside
import de.hugin.app.ui.targets.MacroTargets
import de.hugin.app.ui.targets.TargetProgress
import de.hugin.app.ui.targets.leftText
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.DayTarget
import de.hugin.bridge.FoodCard
import de.hugin.bridge.FoodDay
import de.hugin.bridge.FoodSum
import de.hugin.bridge.FoodTotals
import de.hugin.bridge.PlanWorkout
import kotlin.math.abs

/** The food of the day on Today, beside its target once there is a goal. */
@Composable
fun FoodCard(card: FoodCard, onClick: () -> Unit, onSetGoal: () -> Unit) {
    val target = card.target
    if (target != null) {
        HuginCard(onClick = onClick) { TargetProgress(card.totals, target) }
        return
    }
    HuginCard(onClick = onClick, contentPadding = SetGoalPadding) {
        CardLabel(R.drawable.ic_food, stringResource(R.string.food))
        val totals = card.totals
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
        SetGoalButton(onSetGoal)
    }
}

/** For a card that ends with a button, which brings its own space. */
private val SetGoalPadding =
    PaddingValues(
        start = Space.card,
        top = Space.card,
        end = Space.card,
        bottom = Space.tight,
    )

@Composable
private fun SetGoalButton(onClick: () -> Unit) {
    TextButton(onClick, contentPadding = PaddingValues()) {
        Text(stringResource(R.string.target_set_goal))
    }
}

/**
 * The totals of a day on Food, with its target. A tap shows fibre, sugar and salt too, a row of its
 * own leads to the targets.
 */
@Composable
fun DayTotalsCard(
    log: FoodDay,
    showsAll: Boolean,
    onShowAll: (Boolean) -> Unit,
    onOpenTargets: () -> Unit,
    onOpenTraining: () -> Unit,
) {
    val (totals, target) = log
    HuginCard(
        onClick = { onShowAll(!showsAll) },
        contentPadding = SetGoalPadding,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            FlowRow(
                Modifier.weight(1f),
                horizontalArrangement = Arrangement.SpaceBetween,
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                Kcal(totals.kcal, target)
                if (target != null) {
                    Text(
                        stringResource(target.leftText, abs(target.left).toDouble()),
                        Modifier.padding(end = Space.tight),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
            MoreArrow(showsAll)
        }
        if (target == null) MacroBar(totals.shares, height = ChartMark.barLarge)
        else ProgressBar(target.share, height = ChartMark.barLarge)
        Column {
            GramsAndMore(totals, showsAll, target)
            Appearing(target?.training?.takeIf { it != 0 }) {
                TrainingRow(it, log.training, onOpenTraining)
            }
        }
        if (log.hasGoal) ChangeTargetRow(onOpenTargets) else SetGoalButton(onOpenTargets)
    }
}

@Composable
private fun ChangeTargetRow(onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            stringResource(R.string.target_change),
            Modifier.weight(1f),
            style = MaterialTheme.typography.bodyLarge,
        )
        Icon(
            painterResource(R.drawable.ic_chevron_right),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = Palette.muted,
        )
    }
}

/** +350 for the long run, 2 h 10; a tap opens that. */
@Composable
private fun TrainingRow(kcal: Int, workout: PlanWorkout?, onClick: () -> Unit) {
    Column {
        HorizontalDivider(Modifier.padding(top = Space.gap), color = Palette.track)
        Row(
            Modifier.fillMaxWidth()
                .clickable(role = Role.Button, onClick = onClick)
                .heightIn(min = Space.touchTarget)
                .padding(top = Space.gap),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painterResource(R.drawable.ic_flame),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.accent,
            )
            Text(
                when {
                    workout == null -> stringResource(R.string.training_for_week, kcal.toDouble())
                    workout.race != null ->
                        stringResource(
                            R.string.training_for_race,
                            kcal.toDouble(),
                            workout.inside(),
                        )
                    else -> stringResource(R.string.training_for, kcal.toDouble(), workout.inside())
                },
                Modifier.weight(1f),
                style = MaterialTheme.typography.bodyLarge,
            )
            Chevron()
        }
    }
}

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
        GramsAndMore(totals, showsAll)
        footer()
    }
}

@Composable
private fun GramsAndMore(totals: FoodTotals, showsAll: Boolean, target: DayTarget? = null) {
    Column {
        if (target == null) MacroGrams(totals.protein, totals.carbs, totals.fat)
        else MacroTargets(totals, target)
        Appearing(showsAll, above = Space.tight) { MoreValues(totals) }
    }
}

@Composable
private fun MoreArrow(showsAll: Boolean) {
    val turn = animateFloatAsState(if (showsAll) 180f else 0f, Motion.change(), label = "arrow")
    Icon(
        painterResource(R.drawable.ic_chevron_down),
        stringResource(if (showsAll) R.string.food_fewer_values else R.string.food_more_values),
        Modifier.size(IconSize.large).graphicsLayer { rotationZ = turn.value },
        tint = Palette.muted,
    )
}

@Composable
private fun MoreValues(totals: FoodTotals) {
    val sums =
        listOf(
            R.string.food_fibre to totals.fibre,
            R.string.food_sugar to totals.sugar,
            R.string.food_salt to totals.salt,
        )
    sums.forEach { (name, sum) -> SumRow(stringResource(name), sum) }
}

@Composable
private fun Kcal(kcal: Double, target: DayTarget? = null) {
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
            if (target == null) stringResource(R.string.food_kcal_unit)
            else stringResource(R.string.target_of, target.kcal.toDouble()),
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
