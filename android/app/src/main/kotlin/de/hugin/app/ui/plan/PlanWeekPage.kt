package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.PlanActivity
import de.hugin.bridge.PlanDay
import de.hugin.bridge.PlanDayActual
import de.hugin.bridge.PlanHint
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanOutcome
import de.hugin.bridge.PlanProgress
import de.hugin.bridge.PlanTotals
import de.hugin.bridge.PlanWeekState
import java.time.LocalDate

/** The week from [monday]: its targets, then its days. Outside the plan, where the plan lies. */
@Composable
fun PlanWeekPage(core: Core, monday: LocalDate, today: LocalDate, actions: PlanActions) {
    // Composed with its cards only: an empty column would forget how far it was scrolled.
    val (week, actual, ofToday) =
        core
            .query(monday, today) {
                val isThisWeek = monday == mondayOf(weekPage(today))
                Triple(
                    it.planWeek(monday, today),
                    it.planWeekActual(monday, today),
                    if (isThisWeek) it.planLoad(today) to it.planAdapting(today) else null,
                )
            }
            ?.value ?: return
    val (load, adapting) = ofToday ?: (null to null)
    val state = week.state
    Column(
        Modifier.fillMaxSize()
            // Another card takes the place of the one with the button.
            .ignoringTapsAfter(state.javaClass to adapting?.isPutBack, SETTLE_MILLIS)
            .verticalScroll(rememberScrollState())
            .padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        when (state) {
            is PlanWeekState.InPlan ->
                actual.totals?.let {
                    TargetsCard(state, it, week.canBeFilled, week.hints) {
                        actions.onOpen(PlanSheet.Week(monday))
                    }
                }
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
        adapting?.let { AdaptingCard(it, today) { actions.onOpen(PlanSheet.UndoAdapting(today)) } }
        load?.let { LoadCard(it) }
        if (isInPlan) actual.easyShare?.let { EasyShareCard(it) }
        week.days.zip(actual.days).forEach { (day, done) ->
            if (isInPlan || day.dates.isNotEmpty()) {
                key(day.day) {
                    DayCard(day, done, isInPlan, today, actions)
                }
            }
        }
        OutlinedButton(
            {
                val isThisWeek = week.days.any { it.day == today }
                actions.onOpen(PlanSheet.Date(null, if (isThisWeek) today else monday))
            },
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(stringResource(R.string.plan_date_new))
        }
        val filledFrom = (state as? PlanWeekState.InPlan)?.filledFrom
        if (filledFrom != null && week.canBeFilled) {
            OutlinedButton(
                { actions.onOpen(PlanSheet.Refill(monday, filledFrom)) },
                Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            ) {
                Text(stringResource(R.string.plan_refill))
            }
        }
        if (state !is PlanWeekState.NoPlan) {
            OutlinedButton(
                actions.onOpenTypicalWeeks,
                Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            ) {
                Text(stringResource(R.string.plan_typical_weeks))
            }
        }
    }
}

@Composable
private fun TargetsCard(
    week: PlanWeekState.InPlan,
    totals: PlanTotals,
    canBeFilled: Boolean,
    hints: List<PlanHint>,
    onOpen: () -> Unit,
) {
    HuginCard(onClick = onOpen) {
        val draft = week.draft
        Text(
            draft.phase ?: stringResource(R.string.plan_targets),
            style = MaterialTheme.typography.titleMedium,
        )
        WeekMarks(draft.isKey, draft.isLighter)
        week.filledFrom
            ?.takeIf { canBeFilled }
            ?.let { Caption(stringResource(R.string.plan_filled_from, it)) }
        val untimed = week.untimed.toInt()
        Goal(
            PlanNumber.WEEK_MINUTES,
            totals.minutes,
            totals.isKnown,
            remark =
                if (untimed == 0) null
                else pluralStringResource(R.plurals.plan_untimed, untimed, untimed),
        )
        Goal(PlanNumber.WEEK_CLIMB, totals.climb, totals.isKnown)
        Goal(PlanNumber.WEEK_LONGEST, totals.longest, totals.isKnown)
        if (hints.isNotEmpty()) {
            Column(
                Modifier.padding(top = Space.tight),
                verticalArrangement = Arrangement.spacedBy(Space.tight),
            ) {
                hints.forEach { Caption(it.text()) }
            }
        }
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

/**
 * What is done and still planned of a target, with a bar if there is one, and below it what does
 * not fit and the [remark].
 */
@Composable
private fun Goal(
    number: PlanNumber,
    progress: PlanProgress,
    isKnown: Boolean,
    remark: String? = null,
) {
    Column(
        Modifier.padding(top = Space.tight),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        StartAndEnd(
            end = {
                progress.target?.let {
                    Text(
                        stringResource(R.string.plan_target, number.valueText(it)),
                        Modifier.padding(start = Space.gap),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
        ) {
            Label(stringResource(number.label))
        }
        val done = progress.doneShare
        val planned = progress.plannedShare
        if (done != null && planned != null) {
            SplitBar(
                listOf(done to Palette.accent, planned to Palette.accentSoft),
                ChartMark.barLarge,
            )
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.card)) {
            val amount = progress.done
            when {
                amount != null ->
                    BarKey(
                        Palette.accent,
                        stringResource(R.string.plan_done_amount, number.valueText(amount)),
                    )
                isKnown -> Caption(stringResource(R.string.plan_not_measured))
            }
            if (progress.planned > 0u || !isKnown) {
                BarKey(
                    Palette.accentSoft,
                    stringResource(R.string.plan_planned, number.valueText(progress.planned)),
                )
            }
        }
        progress.off?.let { Caption(number.offText(it, progress.lacksSome)) }
        remark?.let { Caption(it) }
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

/** What is on a day, or [none]. */
@Composable
fun DayCard(
    day: PlanDay,
    done: PlanDayActual,
    isInPlan: Boolean,
    today: LocalDate,
    actions: PlanActions,
    none: String? = null,
    onAdd: (() -> Unit)? = { actions.onOpen(PlanSheet.Workout(null, day.day)) },
) {
    val climbOf = { activity: PlanActivity ->
        actions.onOpen(PlanSheet.Climb(activity.id, activity.day))
    }
    val name = if (day.day.year == today.year) day.day.shortWithWeekday() else day.day.withWeekday()
    WorkoutsCard(
        if (day.day == today) stringResource(R.string.plan_today, name) else name,
        stringResource(R.string.plan_workout_add, name),
        onAdd = onAdd.takeIf { isInPlan },
    ) {
        MovingRows(day.dates, { it.id }) {
            DateRow(it.draft, today) { actions.onOpen(PlanSheet.Date(it.id, day.day)) }
        }
        MovingRows(done.workouts, { it.workout.id }) {
            val outcome = it.outcome
            WorkoutRow(it.workout, outcome) {
                actions.onOpen(
                    if (it.workout.race == null) PlanSheet.Workout(it.workout.id, day.day)
                    else PlanSheet.Date(it.workout.id, day.day)
                )
            }
            (outcome as? PlanOutcome.Done)?.activity?.let { activity ->
                ClimbButton(activity) { climbOf(activity) }
            }
        }
        // Outside the plan nothing is extra.
        val extra = if (isInPlan) done.extra else listOf()
        MovingRows(extra, { it.id }) {
            ExtraRow(it)
            ClimbButton(it) { climbOf(it) }
        }
        if (none != null && day.dates.isEmpty() && done.workouts.isEmpty() && extra.isEmpty()) {
            Box(Modifier.heightIn(min = Space.touchTarget), Alignment.CenterStart) {
                NoneText(none)
            }
        }
    }
}

/** A day with its [title], the button to add a workout, and the rows below. */
@Composable
fun WorkoutsCard(
    title: String,
    addLabel: String,
    onAdd: (() -> Unit)?,
    rows: @Composable () -> Unit,
) {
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
                Text(title, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
                onAdd?.let {
                    RoundButton(R.drawable.ic_plus, addLabel, it, color = Palette.track)
                }
            }
            rows()
        }
    }
}
