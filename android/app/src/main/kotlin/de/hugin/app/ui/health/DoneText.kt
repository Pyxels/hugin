package de.hugin.app.ui.health

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.duration
import de.hugin.app.ui.plan.EffortIcon
import de.hugin.app.ui.plan.doneWord
import de.hugin.app.ui.plan.hasEffort
import de.hugin.app.ui.plan.title
import de.hugin.app.ui.plan.workoutTitle
import de.hugin.bridge.HealthInPlan
import de.hugin.bridge.PlanActivity
import de.hugin.bridge.PlanEasyShare

/** Hard run, the name of a race, or what Garmin calls it */
@Composable
fun HealthInPlan.title(activity: PlanActivity): String =
    when (this) {
        is HealthInPlan.Planned ->
            workout.race
                ?: stringResource(workoutTitle(workout.kind, workout.isHard, workout.isLong))
        is HealthInPlan.Extra,
        is HealthInPlan.NoPlan -> activity.title()
    }

/** Done, as planned, or that it was not planned. Null without a plan. */
@Composable
fun HealthInPlan.text(): String? =
    when (this) {
        is HealthInPlan.Planned -> doneWord(workout.isShorter, workout.isFaster)
        is HealthInPlan.Extra ->
            stringResource(
                if (counts) R.string.health_extra_counts else R.string.health_not_planned
            )
        is HealthInPlan.NoPlan -> null
    }

/** The bars of its effort, for what has one. */
@Composable
fun EffortMark(plan: HealthInPlan) {
    val workout = (plan as? HealthInPlan.Planned)?.workout ?: return
    if (workout.race == null && workout.kind.hasEffort(workout.isHard)) EffortIcon(workout.isHard)
}

/** 17 min hard, or for an easy one how long that was easy. */
@Composable
fun PlanEasyShare.text(plan: HealthInPlan): String {
    val isHard = (plan as? HealthInPlan.Planned)?.workout?.isHard == true && hard.minutes > 0u
    return if (isHard) stringResource(R.string.plan_effort_hard, duration(hard.minutes))
    else stringResource(R.string.plan_effort_easy, duration(easy.minutes))
}
