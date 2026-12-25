package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.PillFlow
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanTypicalWeek
import de.hugin.bridge.PlanWeekDraft
import de.hugin.bridge.PlanWeekSource
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.dayAt
import java.time.LocalDate
import java.time.LocalDateTime

/** The exact goals, the phase, the note and the marks of a week, or removes it. */
@Composable
fun GoalsScreen(core: Core, monday: LocalDate, now: LocalDateTime, actions: TrainingActions) {
    val loaded =
        core.query(monday) { hugin ->
            val week = hugin.planTraining(monday, now)?.week
            (week?.state as? PlanWeekState.InPlan)?.let {
                Triple(it.draft, week.canBeFilled, hugin.planTypicalWeeks())
            }
        }
    val (start, canBeFilled, usualWeeks) = loaded.start(actions.onBack) ?: return
    GoalsForm(
        monday,
        start,
        usualWeeks.takeIf { canBeFilled },
        dayAt(now),
        actions,
    )
}

/** Without [usualWeeks] no day is left to fill, so none is offered. */
@Composable
private fun GoalsForm(
    monday: LocalDate,
    start: PlanWeekDraft,
    usualWeeks: List<PlanTypicalWeek>?,
    today: LocalDate,
    actions: TrainingActions,
) {
    val changes = actions.changes
    val minutes = rememberPlanNumber(PlanNumber.WEEK_MINUTES, start.minutes)
    val climb = rememberPlanNumber(PlanNumber.WEEK_CLIMB, start.climb)
    val longest = rememberPlanNumber(PlanNumber.WEEK_LONGEST, start.longest)
    var phase by rememberSaveable { mutableStateOf(start.phase.orEmpty()) }
    var note by rememberSaveable { mutableStateOf(start.note.orEmpty()) }
    var isBig by rememberSaveable { mutableStateOf(start.isKey) }
    var isEasy by rememberSaveable { mutableStateOf(start.isLighter) }
    // The id of another one than the usual week.
    var other by rememberSaveable {
        mutableStateOf((start.source as? PlanWeekSource.Other)?.id)
    }
    var isByHand by rememberSaveable { mutableStateOf(start.source is PlanWeekSource.None) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var isAsking by rememberSaveable { mutableStateOf(false) }
    val draft =
        PlanWeekDraft(
            minutes = minutes.value,
            climb = climb.value,
            longest = longest.value,
            phase = phase.ifEmpty { null },
            note = note.ifEmpty { null },
            isKey = isBig,
            isLighter = isEasy,
            source =
                other.let {
                    when {
                        isByHand -> PlanWeekSource.None
                        it == null -> PlanWeekSource.Usual
                        else -> PlanWeekSource.Other(it)
                    }
                },
        )
    val numbers = listOf(minutes, climb, longest)
    val hasInput = draft != start || numbers.problem() != null
    val back = askingBack(hasInput, actions.onBack)
    val title = stringResource(R.string.plan_goals)
    val saved = stringResource(R.string.plan_goals_saved)
    val done = { actions.onShowDay(dayToShow(monday, today)) }
    PlanPage(
        title,
        back,
        isForm = true,
        about = weekRange(monday, today),
        bottom = {
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                DeleteButton(stringResource(R.string.plan_week_remove)) { isAsking = true }
                MainButton(
                    stringResource(R.string.save),
                    {
                        error = numbers.problem()
                        if (error == null) {
                            changes.propose(
                                PlanChange.SaveWeek(monday, draft),
                                title,
                                saved,
                                onError = { error = it },
                                onDone = done,
                            )
                        }
                    },
                    Modifier.weight(1f),
                    enabled = !changes.isWriting,
                )
            }
        },
    ) {
        val onEdited = { error = null }
        HuginCard {
            numbers.forEach { PlanNumberField(it, error, onEdited) }
            SwitchRow(stringResource(R.string.plan_easy_week), null, isEasy) { isEasy = it }
            SwitchRow(stringResource(R.string.plan_big_week), null, isBig) { isBig = it }
            PlanTextField(phase, R.string.plan_phase, isLong = false) { phase = it }
            PlanTextField(note, R.string.plan_note, isLong = true) { note = it }
        }
        if (usualWeeks != null) {
            HuginCard {
                Text(
                    stringResource(R.string.plan_workouts_from),
                    style = MaterialTheme.typography.titleMedium,
                )
                PillFlow(
                    usualWeeks + null,
                    if (isByHand) null
                    else usualWeeks.find { if (other == null) it.isUsual else it.id == other },
                    label = {
                        when {
                            it == null -> stringResource(R.string.plan_by_hand)
                            it.isUsual -> stringResource(R.string.plan_usual_week)
                            else -> it.draft.name
                        }
                    },
                    onPick = {
                        isByHand = it == null
                        // Without a goal a week names the usual one too.
                        val isNamed = (start.source as? PlanWeekSource.Other)?.id == it?.id
                        other = it?.takeIf { week -> !week.isUsual || isNamed }?.id
                        error = null
                    },
                )
                if (!hasInput && start.source !is PlanWeekSource.None) {
                    val replace = stringResource(R.string.plan_fill_anew)
                    val about = stringResource(R.string.plan_fill_anew_about)
                    LineButton(
                        replace,
                        {
                            changes.propose(
                                PlanChange.ReplaceOwn(monday),
                                replace,
                                saved,
                                onError = { error = it },
                                about,
                                onDone = done,
                            )
                        },
                        Modifier.fillMaxWidth(),
                        enabled = !changes.isWriting,
                    )
                }
            }
        }
        error?.let { ErrorText(it.text()) }
    }
    if (isAsking) {
        val removed = stringResource(R.string.plan_week_removed)
        DeleteDialog(
            stringResource(R.string.plan_week_remove_question),
            onDelete = {
                changes.make(
                    PlanChange.DeleteWeek(monday),
                    removed,
                    onError = { error = it },
                    onDone = done,
                )
            },
            onClose = { isAsking = false },
            action = stringResource(R.string.plan_week_remove),
        )
    }
}
