package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.health.icon
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.bridge.PlanActivity
import de.hugin.bridge.PlanDate
import de.hugin.bridge.PlanDayWorkout
import de.hugin.bridge.PlanNextDay
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanOutcome
import de.hugin.bridge.PlanTraining
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.PlanWorkout
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.planDaysAhead
import java.time.LocalDate

/** The chosen day: its workout, or a row for each of several, and what else is on it. */
@Composable
fun DayCard(
    training: PlanTraining,
    easier: PlanWorkoutDraft?,
    today: LocalDate,
    actions: TrainingActions,
) {
    val day = training.day
    val isInPlan = training.week.state is PlanWeekState.InPlan
    if (!isInPlan && day.workouts.isEmpty() && day.dates.isEmpty()) return
    val kcal = training.week.calories.find { it.day == day.day }?.kcal
    // Who trained on a day of rest did not rest.
    val workouts =
        day.workouts.filter {
            day.extra.isEmpty() || it.workout.draft.kind != PlanWorkoutKind.REST
        }
    val single = workouts.singleOrNull()
    val open = { workout: PlanWorkout ->
        actions.onSheet(TrainingSheet.Workout(workout.id, day.day))
    }
    day.dates.forEach { DateCard(it, today) { actions.onOpen(TrainingPage.EditDate(it.id)) } }
    if (single?.workout?.draft?.kind == PlanWorkoutKind.REST) {
        FreeDay(training, today, single.workout.draft.note, kcal) { open(single.workout) }
    } else if (single != null) {
        HuginCard(onClick = { open(single.workout) }) {
            WorkoutHead(
                single.workout,
                single.workout.dayAhead(today),
                single.isDone,
                note =
                    when {
                        single.isMissed -> single.workout.draft.sizes().joinToString(DOT)
                        single.isDone -> single.outcomeText()
                        else -> single.workout.draft.note.takeIf { !single.workout.isEased }
                    },
                isMissed = single.isMissed,
                end = { if (kcal != null) KcalPill(kcal) else Chevron() },
            )
            WorkoutBody(single)
            if (isLargeFont() && single.actions.isNotEmpty()) {
                ActionButtons(
                    single,
                    easier,
                    actions.changes,
                    onMove = { actions.onSheet(TrainingSheet.Move(single.workout.id)) },
                    onEdit = { actions.onOpen(TrainingPage.EditDate(single.workout.id)) },
                )
            }
        }
    } else if (workouts.isNotEmpty()) {
        HuginCard {
            StartAndEnd(end = { kcal?.let { KcalPill(it) } }) {
                About(day.day.dayTitle(today))
            }
            Column { workouts.forEach { WorkoutRow(it) { open(it.workout) } } }
        }
    } else if (day.extra.isEmpty() && day.dates.isEmpty()) {
        FreeDay(training, today, note = null, kcal, onClick = null)
    }
    if (day.extra.isNotEmpty()) {
        HuginCard {
            if (workouts.isEmpty()) About(day.day.dayTitle(today))
            day.extra.forEach { ExtraRow(it, actions) }
        }
    }
}

/** Its day, and for a race how far away it is. */
@Composable
private fun PlanWorkout.dayAhead(today: LocalDate): String {
    val title = draft.day.dayTitle(today)
    val days = planDaysAhead(draft.day, today)
    if (race == null || days <= 0) return title
    return listOf(title, pluralStringResource(R.plurals.plan_in_days, days, days)).joinToString()
}

/** What it is, on which day, and how hard. */
@Composable
fun WorkoutHead(
    workout: PlanWorkout,
    day: String,
    isDone: Boolean,
    note: String? = null,
    isMissed: Boolean = false,
    end: @Composable () -> Unit,
) {
    val draft = workout.draft
    val isRace = workout.race != null
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (!isLargeFont()) {
            when {
                isDone ->
                    CircleIcon(R.drawable.ic_check, color = Palette.accent, tint = Palette.onAccent)
                isRace ->
                    CircleIcon(R.drawable.ic_flag, color = Palette.text, tint = Palette.surface)
                else -> CircleIcon(draft.kind.icon)
            }
        }
        Column(Modifier.weight(1f)) {
            Caption(day)
            TitleAndEffort(
                workout,
                MaterialTheme.typography.titleLarge,
                title =
                    workout.title().let {
                        if (isMissed) stringResource(R.string.plan_workout_missed, it) else it
                    },
                hasEffort = workout.hasEffort && !isMissed,
            )
            note?.let {
                Text(
                    it,
                    color = Palette.muted,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.titleSmall,
                )
            }
        }
        end()
    }
}

/** Hard run with the bars of its effort. A race and what has no effort go without. */
@Composable
fun TitleAndEffort(
    workout: PlanWorkout,
    style: TextStyle,
    color: Color = Palette.text,
    title: String = workout.title(),
    hasEffort: Boolean = workout.hasEffort,
) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            title,
            Modifier.weight(1f, fill = false).semantics { heading() },
            color = color,
            style = style,
        )
        if (hasEffort) EffortIcon(workout.draft.isHard)
    }
}

/** Strength and the like only when it is hard. */
val PlanWorkout.hasEffort: Boolean
    get() = race == null && draft.kind.hasEffort(draft.isHard)

fun PlanWorkoutKind.hasEffort(isHard: Boolean): Boolean =
    this != PlanWorkoutKind.REST && (isHard || isOnFoot || this == PlanWorkoutKind.TOURING)

private val PlanDayWorkout.isMissed: Boolean
    get() = outcome is PlanOutcome.NotDone

val PlanDayWorkout.isDone: Boolean
    get() = outcome is PlanOutcome.Done

/** Its sizes and its note, or what became of it. */
@Composable
private fun WorkoutBody(day: PlanDayWorkout) {
    val workout = day.workout
    val draft = workout.draft
    if (day.isMissed) MissedTime(day)
    else if (!day.isDone) {
        day.outcomeText()?.let { Text(it, style = MaterialTheme.typography.bodyLarge) }
        Facts(draft)
    }
    (workout.added?.text() ?: workout.plannedText())?.let { Caption(it) }
}

/** 1 h 38 of 1 h 50, or that it is missed; null while it is only planned. */
@Composable
fun PlanDayWorkout.outcomeText(): String? =
    when (val outcome = outcome) {
        null,
        is PlanOutcome.Ahead -> null
        is PlanOutcome.Waiting -> stringResource(R.string.plan_outcome_waiting)
        is PlanOutcome.Unknown -> stringResource(R.string.plan_outcome_unknown)
        is PlanOutcome.NotDone -> stringResource(R.string.plan_outcome_missed)
        is PlanOutcome.Skipped -> stringResource(R.string.plan_outcome_skipped_about)
        is PlanOutcome.Done -> {
            val done = outcome.activity?.minutes
            val planned = workout.draft.minutes
            if (done != null && planned != null)
                stringResource(
                    R.string.plan_done_of,
                    PlanNumber.WORKOUT_MINUTES.valueText(done),
                    PlanNumber.WORKOUT_MINUTES.valueText(planned),
                )
            else outcome.word()
        }
    }

/** Done, as planned */
@Composable
fun PlanOutcome.Done.word(): String =
    if (activity == null) stringResource(R.string.plan_outcome_marked)
    else doneWord(isShorter, isFaster)

@Composable
fun doneWord(isShorter: Boolean, isFaster: Boolean): String =
    when {
        isShorter && isFaster ->
            stringResource(R.string.plan_outcome_shorter) +
                DOT +
                stringResource(R.string.plan_outcome_faster)
        isShorter -> stringResource(R.string.plan_outcome_shorter)
        isFaster -> stringResource(R.string.plan_outcome_faster)
        else -> stringResource(R.string.plan_outcome_done)
    }

/** The time, distance and climbing in large, below each other when they do not fit. */
@Composable
fun Facts(draft: PlanWorkoutDraft, style: TextStyle = MaterialTheme.typography.titleLarge) {
    val sizes = draft.sizes()
    if (sizes.isEmpty()) return
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        sizes.forEachIndexed { index, size ->
            val gap = if (index < sizes.lastIndex) Space.gap else 0.dp
            Text(size, Modifier.padding(end = gap), style = style)
        }
    }
}

/** Where the time of a missed workout went. */
@Composable
fun MissedTime(day: PlanDayWorkout) {
    val left = day.leftOut
    if (day.moves.isEmpty() && left.minutes == 0u && left.climb == 0u) return
    val moved = day.moves.sumOf { it.amount.minutes }
    Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
        MissedBar(moved, left.minutes)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.card)) {
            day.moves.forEach { move ->
                move.amount.text()?.let {
                    val text = stringResource(R.string.plan_range, it, move.to.dayOfWeek.long())
                    Text(text, style = MaterialTheme.typography.labelLarge)
                }
            }
            left.text()?.let { Label(stringResource(R.string.plan_left_out, it)) }
        }
    }
}

@Composable
private fun MissedBar(moved: UInt, left: UInt) {
    val all = moved + left
    if (all == 0u) return
    Row(
        Modifier.fillMaxWidth().height(IconSize.small),
        horizontalArrangement = Arrangement.spacedBy(ChartMark.segmentGap),
    ) {
        if (moved > 0u) {
            Canvas(Modifier.weight(moved.toFloat()).fillMaxHeight()) {
                drawMoved(Offset.Zero, size, WeekMark.corner.toPx())
            }
        }
        if (left > 0u) {
            Box(
                Modifier.weight(left.toFloat())
                    .fillMaxHeight()
                    .background(Palette.track, RoundedCornerShape(WeekMark.corner))
            )
        }
    }
}

@Composable
private fun WorkoutRow(day: PlanDayWorkout, onClick: () -> Unit) {
    val workout = day.workout
    IconRow(
        if (day.isDone) R.drawable.ic_check else workout.draft.kind.icon,
        onClick,
        color = if (day.isDone) Palette.accent else Palette.track,
        tint = if (day.isDone) Palette.onAccent else Palette.text,
        end = {
            workout.draft.minutes?.let {
                Text(
                    PlanNumber.WORKOUT_MINUTES.valueText(it),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        },
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                workout.title(),
                Modifier.weight(1f, fill = false),
                style = MaterialTheme.typography.bodyLarge,
            )
            if (workout.draft.isHard) EffortIcon(isHard = true)
        }
        day.outcomeText()?.let { Caption(it) }
    }
}

/** A row that leads on, with an icon in a circle. */
@Composable
fun IconRow(
    @DrawableRes icon: Int,
    onClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
    color: Color = Palette.track,
    tint: Color = Palette.text,
    end: @Composable () -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    val button =
        if (onClick == null) Modifier
        else
            Modifier.clip(MaterialTheme.shapes.small)
                .clickable(role = Role.Button, onClick = onClick)
    Row(
        modifier
            .then(button)
            .fillMaxWidth()
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight)
            .semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CircleIcon(icon, IconSize.mark, color, tint)
        Column(Modifier.weight(1f), content = content)
        end()
        if (onClick != null) Chevron()
    }
}

/** An activity that was not planned. The climbing of a treadmill is entered here. */
@Composable
private fun ExtraRow(activity: PlanActivity, actions: TrainingActions) {
    IconRow(activity.sport.icon(), onClick = null) {
        Text(
            stringResource(R.string.plan_not_planned, activity.title()),
            style = MaterialTheme.typography.titleMedium,
        )
        Caption((activity.sizes() + stringResource(R.string.plan_counts)).joinToString(DOT))
    }
    ClimbButton(activity) { actions.onSheet(TrainingSheet.Climb(activity.id)) }
}

/** Below an indoor [activity], which has no climbing of its own. */
@Composable
fun ClimbButton(activity: PlanActivity, onOpen: () -> Unit) {
    if (!activity.takesClimb) return
    TextButton(onOpen, contentPadding = PaddingValues()) {
        Text(
            stringResource(
                if (activity.entered == null) R.string.plan_climb_enter
                else R.string.plan_climb_change
            )
        )
    }
}

/** A day of rest or with nothing on it, and what comes next. */
@Composable
private fun FreeDay(
    training: PlanTraining,
    today: LocalDate,
    note: String?,
    kcal: Int?,
    onClick: (() -> Unit)?,
) {
    val day = training.day.day
    HuginCard(onClick = onClick) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (!isLargeFont()) CircleIcon(R.drawable.ic_moon)
            Column(Modifier.weight(1f)) {
                Caption(day.dayTitle(today))
                Text(
                    stringResource(
                        when {
                            training.week.isEmpty && day >= today -> R.string.plan_status_nothing
                            day == today -> R.string.plan_rest_today
                            else -> R.string.plan_rest
                        }
                    ),
                    style = MaterialTheme.typography.titleLarge,
                )
                note?.let { About(it) }
                if (day == today) training.next?.let { About(it.text(today)) }
            }
            if (kcal != null) KcalPill(kcal) else if (onClick != null) Chevron()
        }
    }
}

/** Tomorrow: easy run, 55 min */
@Composable
fun PlanNextDay.text(today: LocalDate): String {
    val what =
        workouts
            .map { it.inside() }
            .let {
                if (it.size == 1) it.first()
                else stringResource(R.string.plan_and, it.dropLast(1).joinToString(), it.last())
            }
    return stringResource(R.string.plan_next_day, day.namedAhead(today), what)
}

/** Days off or a note, which a tap changes. */
@Composable
fun DateCard(date: PlanDate, today: LocalDate, onClick: () -> Unit) {
    val draft = date.draft
    HuginCard(onClick = onClick) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (!isLargeFont()) CircleIcon(draft.kind.icon)
            Column(Modifier.weight(1f)) {
                Caption(
                    listOfNotNull(
                            stringResource(draft.kind.label).takeIf { it != draft.name },
                            range(draft.firstDay, draft.lastDay, today),
                        )
                        .joinToString(DOT)
                )
                Text(draft.name, style = MaterialTheme.typography.titleMedium)
                draft.note?.let { About(it) }
            }
            Chevron()
        }
    }
}

/** +350 kcal, the calories for the training of a day. */
@Composable
fun KcalPill(kcal: Int) {
    Row(
        Modifier.background(Palette.ground, CircleShape)
            .padding(horizontal = Space.gap, vertical = Space.tight)
            .semantics(mergeDescendants = true) {},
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
            stringResource(R.string.training_kcal, kcal.toDouble()),
            style = MaterialTheme.typography.labelLarge,
        )
    }
}
