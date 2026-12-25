package de.hugin.app.ui.targets

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.oneDecimal
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.ExpenditureOrigin
import de.hugin.bridge.LearningState
import de.hugin.bridge.ProposalReason
import de.hugin.bridge.TargetChoice
import de.hugin.bridge.TargetGoal
import de.hugin.bridge.TargetLimit
import de.hugin.bridge.TargetOutlook
import kotlin.math.abs

@get:StringRes
val TargetGoal.label: Int
    get() =
        when (this) {
            TargetGoal.LOSE -> R.string.target_lose
            TargetGoal.HOLD -> R.string.target_hold
            TargetGoal.GAIN -> R.string.target_gain
        }

/** A change in kg as 0.4, or 0.04 where that would be 0. */
private fun roughly(weeklyKg: Double): String {
    val kg = abs(weeklyKg)
    return if (kg < 0.05) kg.short() else kg.oneDecimal()
}

/** Lose 0.4 kg a week, to 0.01 kg if it [isExact] */
@Composable
fun goalText(goal: TargetGoal, weeklyKg: Double, isExact: Boolean = false): String {
    val kg = if (isExact) abs(weeklyKg).short() else roughly(weeklyKg)
    return goalText(goal, stringResource(R.string.target_kg, kg))
}

/** 110 less, 60 more or same */
@Composable
fun changeText(change: Int): String =
    when {
        change < 0 -> stringResource(R.string.proposal_less, -change.toDouble())
        change > 0 -> stringResource(R.string.proposal_more, change.toDouble())
        else -> stringResource(R.string.target_same)
    }

/** Lose 0.5 % of your weight a week, where the weight is not at hand. */
@Composable
fun goalPercentText(goal: TargetGoal, weeklyPercent: Double): String =
    goalText(goal, percentOfWeight(weeklyPercent))

@Composable
private fun goalText(goal: TargetGoal, amount: String): String =
    when (goal) {
        TargetGoal.LOSE -> stringResource(R.string.target_goal_lose, amount)
        TargetGoal.HOLD -> stringResource(R.string.target_goal_hold)
        TargetGoal.GAIN -> stringResource(R.string.target_goal_gain, amount)
    }

@Composable
fun percentOfWeight(percent: Double): String =
    stringResource(R.string.target_percent_of_weight, percent.short())

/** What the scale will say, also when a limit keeps it from the goal. */
@Composable
fun rateText(weeklyKg: Double): String =
    when {
        weeklyKg < 0 -> stringResource(R.string.target_rate_less, roughly(weeklyKg))
        weeklyKg > 0 -> stringResource(R.string.target_rate_more, roughly(weeklyKg))
        else -> stringResource(R.string.target_rate_same)
    }

/**
 * What a target leads to that does not lead to the goal, and which limit is the reason. The rate is
 * to 0.01 kg if it [isExact] or would look like that of the goal.
 */
@Composable
fun OffGoal(outlook: TargetOutlook, isExact: Boolean = false) {
    val kg = outlook.weeklyKg
    val rate =
        if (isExact || roughly(kg) == roughly(outlook.goalKg)) abs(kg).short() else roughly(kg)
    Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
        About(
            when {
                kg < 0 -> stringResource(R.string.target_off_goal_less, rate)
                kg > 0 -> stringResource(R.string.target_off_goal_more, rate)
                else -> stringResource(R.string.target_off_goal_same)
            }
        )
        outlook.limit?.let { About(stringResource(it.text)) }
    }
}

@get:StringRes
val TargetLimit.text: Int
    get() =
        when (this) {
            TargetLimit.WEEKLY_LOSS -> R.string.target_limit_weekly_loss
            TargetLimit.SHARE -> R.string.target_limit_share
            TargetLimit.FLOOR -> R.string.target_limit_floor
        }

/** Why the higher days get less than chosen, null when they do not. */
@Composable
fun TargetOutlook.higherLimitText(): String? =
    when (val percent = higherLimit?.toInt()) {
        null -> null
        0 -> stringResource(R.string.target_higher_none)
        else -> stringResource(R.string.target_higher_limit, percent)
    }

/** The label of a kcal target, which is that of no single day when there are higher ones. */
@get:StringRes
val TargetChoice.dailyLabel: Int
    get() = if (higherDays.isEmpty()) R.string.target_daily else R.string.target_daily_mean

@get:StringRes
val ExpenditureOrigin.text: Int
    get() =
        when (this) {
            ExpenditureOrigin.GARMIN -> R.string.expenditure_garmin
            ExpenditureOrigin.TYPED -> R.string.expenditure_typed
            ExpenditureOrigin.LEARNED -> R.string.expenditure_learned
        }

@Composable
fun LearningState.text(): String =
    when (this) {
        LearningState.Ready -> stringResource(R.string.expenditure_ready)
        LearningState.NeverWeighed -> stringResource(R.string.expenditure_never_weighed)
        LearningState.NoRecentWeight -> stringResource(R.string.expenditure_no_weight)
        is LearningState.FewDays ->
            stringResource(R.string.expenditure_few_days, counted.toInt(), needed.toInt())
        is LearningState.ShortWindow ->
            stringResource(R.string.expenditure_short_window, days.toInt(), needed.toInt())
        is LearningState.FewRecentDays ->
            stringResource(R.string.expenditure_few_recent_days, counted.toInt(), needed.toInt())
    }

@get:StringRes
val ProposalReason.text: Int
    get() =
        when (this) {
            ProposalReason.BURNS_LESS -> R.string.proposal_burns_less
            ProposalReason.BURNS_MORE -> R.string.proposal_burns_more
            ProposalReason.WEIGHT -> R.string.proposal_weight
        }
