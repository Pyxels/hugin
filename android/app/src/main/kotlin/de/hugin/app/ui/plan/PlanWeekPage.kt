package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.PlanDay
import de.hugin.bridge.PlanGoal
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanWeekState
import java.time.LocalDate

/** The week from [monday]: its targets, then its days. Outside the plan, where the plan lies. */
@Composable
fun PlanWeekPage(core: Core, monday: LocalDate, today: LocalDate, actions: PlanActions) {
    // Composed with its cards only: an empty column would forget how far it was scrolled.
    val week = core.query(monday) { it.planWeek(monday) }?.value ?: return
    val state = week.state
    Column(
        Modifier.fillMaxSize()
            // Another card takes the place of the one with the button.
            .ignoringTapsAfter(state.javaClass, SETTLE_MILLIS)
            .verticalScroll(rememberScrollState())
            .padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        when (state) {
            is PlanWeekState.InPlan -> TargetsCard(state) { actions.onOpen(PlanSheet.Week(monday)) }
            is PlanWeekState.NoPlan -> NoPlanCard(actions.onAddWeek, actions.onImport)
            is PlanWeekState.BeforePlan ->
                OutsideCard(
                    stringResource(R.string.plan_before, state.firstMonday.withWeekday()),
                    stringResource(R.string.plan_show_first),
                ) {
                    actions.onShowWeek(state.firstMonday)
                }
            is PlanWeekState.Gap ->
                OutsideCard(
                    stringResource(R.string.plan_gap),
                    stringResource(R.string.plan_put_back),
                ) {
                    actions.onPutBack(monday)
                }
            is PlanWeekState.AfterPlan ->
                OutsideCard(
                    stringResource(R.string.plan_after, state.lastSunday.withWeekday()),
                    stringResource(R.string.plan_add_week),
                    actions.onAddWeek,
                )
        }
        val isInPlan = state is PlanWeekState.InPlan
        week.days
            .filter { isInPlan || it.dates.isNotEmpty() }
            .forEach { key(it.day) { DayCard(it, isInPlan, today, actions) } }
        OutlinedButton(
            {
                val isThisWeek = week.days.any { it.day == today }
                actions.onOpen(PlanSheet.Date(null, if (isThisWeek) today else monday))
            },
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(stringResource(R.string.plan_date_new))
        }
    }
}

@Composable
private fun TargetsCard(week: PlanWeekState.InPlan, onOpen: () -> Unit) {
    HuginCard(onClick = onOpen) {
        val draft = week.draft
        Text(
            draft.phase ?: stringResource(R.string.plan_targets),
            style = MaterialTheme.typography.titleMedium,
        )
        WeekMarks(draft.isKey, draft.isLighter)
        Goal(PlanNumber.WEEK_MINUTES, week.minutes)
        Goal(PlanNumber.WEEK_CLIMB, week.climb)
        Goal(PlanNumber.WEEK_LONGEST, week.longest)
        draft.note?.let { About(it) }
    }
}

/** Says what makes a week special. */
@Composable
fun WeekMarks(isKey: Boolean, isLighter: Boolean) {
    if (!isKey && !isLighter) return
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
        if (isKey) CardLabel(R.drawable.ic_star, stringResource(R.string.plan_key_week))
        if (isLighter) {
            CardLabel(R.drawable.ic_arrow_down, stringResource(R.string.plan_lighter_week))
        }
    }
}

/** What is planned against its target, with a bar if there is one. */
@Composable
private fun Goal(number: PlanNumber, goal: PlanGoal) {
    val planned = number.valueText(goal.planned)
    Column(
        Modifier.padding(top = Space.tight),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        StartAndEnd(
            end = {
                Text(
                    goal.target?.let {
                        stringResource(R.string.plan_of_target, planned, number.valueText(it))
                    } ?: stringResource(R.string.plan_planned, planned),
                    Modifier.padding(start = Space.gap),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        ) {
            Text(
                stringResource(number.label),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        goal.share?.let { ProgressBar(it) }
    }
}

@Composable
private fun OutsideCard(text: String, action: String, onAction: () -> Unit) {
    HuginCard {
        Text(text, style = MaterialTheme.typography.titleMedium)
        Button(
            onAction,
            Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(action)
        }
    }
}

@Composable
private fun DayCard(day: PlanDay, canAdd: Boolean, today: LocalDate, actions: PlanActions) {
    val name = day.day.shortWithWeekday()
    HuginCard(
        contentPadding =
            PaddingValues(
                start = Space.card,
                top = Space.tight,
                end = Space.gap,
                bottom = Space.tight,
            )
    ) {
        Column {
            Row(
                Modifier.heightIn(min = Space.touchTarget),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    if (day.day == today) stringResource(R.string.plan_today, name) else name,
                    Modifier.weight(1f),
                    style = MaterialTheme.typography.titleMedium,
                )
                if (canAdd) {
                    RoundButton(
                        R.drawable.ic_plus,
                        stringResource(R.string.plan_workout_add, name),
                        { actions.onOpen(PlanSheet.Workout(null, day.day)) },
                        color = Palette.track,
                    )
                }
            }
            MovingRows(day.dates, { it.id }) {
                DateRow(it.draft, today) { actions.onOpen(PlanSheet.Date(it.id, day.day)) }
            }
            MovingRows(day.workouts, { it.id }) {
                WorkoutRow(it.draft) { actions.onOpen(PlanSheet.Workout(it.id, day.day)) }
            }
        }
    }
}
