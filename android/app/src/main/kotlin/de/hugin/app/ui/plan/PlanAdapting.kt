package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanAdapting
import de.hugin.bridge.PlanAmount
import de.hugin.bridge.PlanEasierDay
import de.hugin.bridge.PlanEasierWorkout
import de.hugin.bridge.PlanHoldBack
import de.hugin.bridge.PlanOutcome
import de.hugin.bridge.PlanRelief
import de.hugin.bridge.PlanShare
import de.hugin.bridge.PlanWorkout
import java.time.LocalDate

/** What this week makes up for, and first of all why it does not; nothing without either. */
@Composable
fun AdaptingCard(adapting: PlanAdapting, today: LocalDate, onPutBack: () -> Unit) {
    val added = adapting.added
    val lines =
        adapting.heldBack.map { it.text(today) } +
            listOfNotNull(
                when {
                    adapting.isPutBack ->
                        stringResource(
                            if (added == null) R.string.plan_as_planned
                            else R.string.plan_rest_as_planned
                        )
                    adapting.heldBack.isEmpty() -> null
                    added != null -> stringResource(R.string.plan_held_back_more)
                    else -> stringResource(R.string.plan_held_back, days(adapting.missedOn))
                },
                added?.text(),
                adapting.leftOut.text()?.let { stringResource(R.string.plan_left_out, it) },
            )
    if (lines.isEmpty()) return
    HuginCard(Modifier.fillMaxWidth()) {
        CardLabel(R.drawable.ic_sync, stringResource(R.string.plan_adapting))
        Text(lines.first(), style = MaterialTheme.typography.titleMedium)
        lines.drop(1).forEach { About(it) }
        if (adapting.canBePutBack) {
            OutlinedButton(
                onPutBack,
                Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
            ) {
                Text(stringResource(R.string.plan_undo_adapting))
            }
        }
    }
}

/** 35 min from Tuesday added, or null for nothing */
@Composable
fun PlanShare.text(): String? {
    val amount = amount.text() ?: return null
    return if (from.isEmpty()) stringResource(R.string.plan_added, amount)
    else stringResource(R.string.plan_added_from, amount, days(from))
}

/** Tuesday, Thursday and Friday */
@Composable
private fun days(days: List<LocalDate>): String = inWords(days.map { it.dayOfWeek.long() })

/** 35 min and 100 m up, or null for nothing. */
@Composable
private fun PlanAmount.text(): String? {
    val sizes = sizes(minutes.takeIf { it > 0u }, distance = null, climb.takeIf { it > 0u })
    return if (sizes.isEmpty()) null else inWords(sizes)
}

/** The last two with an "and". */
@Composable
private fun inWords(words: List<String>): String =
    if (words.size == 1) words.first()
    else stringResource(R.string.plan_and, words.dropLast(1).joinToString(), words.last())

@Composable
private fun PlanHoldBack.text(today: LocalDate): String =
    when (this) {
        is PlanHoldBack.Amber ->
            if (on == today) stringResource(R.string.plan_held_amber)
            else stringResource(R.string.plan_held_amber_on, on.dayOfWeek.long())
        is PlanHoldBack.Red ->
            if (on == today) stringResource(R.string.plan_held_red)
            else stringResource(R.string.plan_held_red_on, on.dayOfWeek.long())
        is PlanHoldBack.Pain -> stringResource(R.string.plan_held_pain)
        is PlanHoldBack.LoadTooFast -> stringResource(R.string.plan_held_load)
    }

/** Whether it was planned as hard and made easy. */
val PlanWorkout.isEased: Boolean
    get() = planned?.isHard == true && !draft.isHard

/** What was planned of a workout that is shown otherwise. Its note is for how hard it was. */
@Composable
fun PlanWorkout.plannedText(): String? {
    val planned = planned ?: return null
    if (isEased) {
        return planned.note?.let { stringResource(R.string.plan_planned_hard_note, it) }
            ?: stringResource(R.string.plan_planned_hard)
    }
    val sizes = sizes(planned.minutes, planned.distance, planned.climb)
    return stringResource(R.string.plan_planned_size, sizes.joinToString(" \u00B7 "))
}

/** What the morning offers for today's workouts, in the result of the check-in. */
@Composable
fun EasierDay(core: Core, day: PlanEasierDay) {
    if (day.isRaceAtRisk) RaceCare()
    if (day.workouts.isEmpty()) return
    Column {
        Label(stringResource(R.string.plan_training_today))
        day.workouts.forEach {
            WorkoutRow(it.workout, PlanOutcome.Skipped.takeIf { _ -> it.chosen == PlanRelief.REST })
            EasierButtons(core, it)
        }
    }
}

@Composable
fun RaceCare() {
    Text(stringResource(R.string.plan_race_care), style = MaterialTheme.typography.titleMedium)
}

/**
 * Below the row of a workout: what makes it easier, or the way back from what was chosen. One takes
 * the place of the other, so what is around them ignores taps for a moment.
 */
@Composable
fun EasierButtons(core: Core, easier: PlanEasierWorkout) {
    val id = easier.workout.id
    FlowRow(
        Modifier.padding(start = IconSize.mark + Space.gap),
        horizontalArrangement = Arrangement.spacedBy(Space.card),
    ) {
        if (easier.chosen != null) {
            EasierButton(stringResource(R.string.plan_relief_undo)) {
                core.send { it.makePlanWorkoutEasier(id, null) }
            }
        }
        easier.offers.forEach { relief ->
            val text =
                when (relief) {
                    PlanRelief.EASY -> R.string.plan_relief_easy
                    PlanRelief.REST -> R.string.plan_relief_rest
                }
            EasierButton(stringResource(text)) {
                core.send { it.makePlanWorkoutEasier(id, relief) }
            }
        }
    }
}

@Composable
private fun EasierButton(text: String, onClick: () -> Unit) {
    TextButton(
        onClick,
        Modifier.heightIn(min = Space.touchTarget),
        contentPadding = PaddingValues(),
    ) {
        Text(text)
    }
}
