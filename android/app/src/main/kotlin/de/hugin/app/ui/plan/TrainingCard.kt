package de.hugin.app.ui.plan

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import de.hugin.app.R
import de.hugin.app.ui.checkins.advice
import de.hugin.app.ui.checkins.color
import de.hugin.app.ui.checkins.reasons
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.NewMark
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.SeasonMark
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.MorningSignal
import de.hugin.bridge.PlanBars
import de.hugin.bridge.PlanColumn
import de.hugin.bridge.PlanColumnPart
import de.hugin.bridge.PlanDateDraft
import de.hugin.bridge.PlanDateKind
import de.hugin.bridge.PlanDayAction
import de.hugin.bridge.PlanDayWorkout
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanOutcome
import de.hugin.bridge.PlanPartState
import de.hugin.bridge.PlanStatusKind
import de.hugin.bridge.PlanTraining
import de.hugin.bridge.PlanTrainingDay
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.SignalLevel
import java.time.LocalDate

/** How high the days of the sample are, of a card without a plan. */
private val SampleShares = listOf(0.0, 0.47, 0.42, 0.45, 0.28, 1.0, 0.42)

/**
 * Today's training on Today and Health, with its week and the signal of the morning, or without a
 * plan the way to one. A bad morning has its buttons here. The coach is in Training, so a new
 * answer of his is marked here too.
 */
@Composable
fun TrainingCard(
    plan: DayOfPlan?,
    today: LocalDate,
    changes: PlanChanges,
    hasNewAnswer: Boolean,
    onOpen: () -> Unit,
    onSetUp: () -> Unit,
) {
    if (plan == null) {
        NoPlan(hasNewAnswer, onOpen, onSetUp)
        return
    }
    val (training, easier) = plan
    val workouts = training.day.workouts.filter { it.workout.draft.kind != PlanWorkoutKind.REST }
    val shown = workouts.find { it.workout.id == training.day.foremost }
    // Its first day has it as a workout.
    val timeOff = training.day.timeOff
    val isRaceDay = shown?.workout?.race != null || shown == null && training.day.race != null
    // The second of a double tap must not open the plan.
    HuginCard(Modifier.ignoringTapsAfter(shown to changes.isWriting, SETTLE_MILLIS), onOpen) {
        TopRow(hasNewAnswer) {
            if (isRaceDay) Strong(stringResource(R.string.plan_race_day))
            else if (shown?.isOver != true) Morning(training)
        }
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(
                Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(ChartMark.line),
            ) {
                // What was done or is a race stands above time off.
                if (shown == null || timeOff != null && !isRaceDay && !shown.isDone)
                    Free(training, today, shown?.let { workouts })
                else Shown(shown, workouts.filter { it !== shown }, training, today)
            }
            when {
                isRaceDay ->
                    CircleIcon(
                        R.drawable.ic_flag,
                        SeasonMark.raceCircle,
                        Palette.text,
                        Palette.surface,
                    )
                !isLargeFont() -> SmallWeek(training.week.columns, today)
            }
        }
        val race = training.race
        when {
            isRaceDay -> {
                if (race == null) return@HuginCard
                HorizontalDivider(Modifier.padding(top = Space.tight), color = Palette.track)
                val days = race.daysLeft.toInt()
                Caption(
                    pluralStringResource(R.plurals.plan_next_race, days, race.name, days),
                    Modifier.padding(top = Space.tight),
                )
            }
            shown != null && PlanDayAction.KEEP in shown.actions -> {
                training.reasons()?.let { About(it) }
                ActionButtons(
                    shown,
                    easier,
                    changes,
                    onMove = {},
                    Modifier.padding(top = Space.tight),
                )
            }
            else -> {
                training.week.number?.let { number ->
                    training.week.bars?.let { WeekLine(number, it) }
                }
                shown?.let { SkipOnTimeOff(it, changes) }
            }
        }
    }
}

/** Skips what is still planned on time off. Moving and the rest are in Training. */
@Composable
fun SkipOnTimeOff(day: PlanDayWorkout, changes: PlanChanges) {
    if (day.main != PlanDayAction.SKIP) return
    ActionButtons(
        day.copy(actions = listOf(PlanDayAction.SKIP)),
        easier = null,
        changes,
        onMove = {},
        Modifier.padding(top = Space.tight),
    )
}

/** Nothing more to do for it today. */
private val PlanDayWorkout.isOver: Boolean
    get() = isDone || outcome is PlanOutcome.Skipped

@Composable
private fun TopRow(hasNewAnswer: Boolean, end: @Composable () -> Unit = {}) {
    StartAndEnd(Modifier.fillMaxWidth(), end = { end() }) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CardLabel(R.drawable.ic_run, stringResource(R.string.training))
            if (hasNewAnswer) NewMark()
        }
    }
}

/** The signal of this morning in a few words. */
@Composable
private fun Morning(training: PlanTraining) {
    val (color, text) =
        when {
            training.hurts -> Palette.signalRed to R.string.plan_status_pain
            else -> {
                val level = training.signal?.level ?: return
                val isOff = training.week.status?.kind is PlanStatusKind.TimeOff
                if (isOff && level == SignalLevel.GREEN) return
                level.color to level.advice
            }
        }
    Row(
        Modifier.padding(start = Space.gap).semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(ChartMark.marker).background(color, CircleShape))
        Strong(stringResource(text))
    }
}

/** Why the morning is a bad one. */
@Composable
fun PlanTraining.reasons(): String? =
    if (hurts) stringResource(R.string.plan_status_pain_about) else signal?.reasons()

/** The signal whose values [TrainingCard] names, above the buttons of a bad morning. */
val PlanTraining.namedSignal: MorningSignal?
    get() {
        val shown = day.workouts.find { it.workout.id == day.foremost }
        val asks =
            shown != null && shown.workout.race == null && PlanDayAction.KEEP in shown.actions
        return signal?.takeIf { asks && !hurts }
    }

@Composable
private fun Strong(text: String) = Text(text, style = MaterialTheme.typography.labelLarge)

@Composable
private fun Title(text: String) =
    Text(
        text,
        Modifier.semantics { heading() },
        style = MaterialTheme.typography.headlineSmall,
    )

@Composable
private fun Shown(
    shown: PlanDayWorkout,
    others: List<PlanDayWorkout>,
    training: PlanTraining,
    today: LocalDate,
) {
    val workout = shown.workout
    val isSkipped = shown.outcome is PlanOutcome.Skipped
    if (shown.isDone) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.weight(1f, fill = false)) { Title(workout.title()) }
            Icon(
                painterResource(R.drawable.ic_check),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = Palette.accent,
            )
        }
    } else {
        TitleAndEffort(
            workout,
            MaterialTheme.typography.headlineSmall,
            if (isSkipped) Palette.muted else Palette.text,
            hasEffort = workout.hasEffort && !isSkipped,
        )
    }
    val sizes = (shown.outcome as? PlanOutcome.Done)?.activity?.sizes() ?: workout.draft.sizes()
    val text =
        if (isSkipped) stringResource(R.string.plan_outcome_skipped) else sizes.joinToString(DOT)
    if (text.isNotEmpty()) Strong(text)
    val outcome = shown.outcome
    val more =
        when {
            others.isNotEmpty() ->
                stringResource(
                    R.string.plan_and_more,
                    others.map { it.workout.inside() }.joinToString(),
                )
            outcome is PlanOutcome.Done -> outcome.word()
            outcome is PlanOutcome.Waiting -> stringResource(R.string.plan_outcome_waiting)
            isSkipped -> training.next?.text(today)
            workout.isEased -> workout.plannedText()
            else -> workout.draft.note
        }
    more?.let {
        Text(
            it,
            color = Palette.muted,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.titleSmall,
        )
    }
}

/** The race that goes on, on a day without a workout of its own. */
private val PlanTrainingDay.race: PlanDateDraft?
    get() = dates.find { it.draft.kind == PlanDateKind.RACE }?.draft

val PlanTrainingDay.timeOff: PlanDateDraft?
    get() = dates.find { it.draft.kind == PlanDateKind.TIME_OFF }?.draft

/** Hard run is still planned: on time off, what waits to be skipped. */
@Composable
fun stillPlanned(workouts: List<PlanDayWorkout>): String? {
    val names = workouts.filter { it.main == PlanDayAction.SKIP }.map { it.workout.title() }
    if (names.isEmpty()) return null
    val text = listed(listOf(names.first()) + names.drop(1).map { it.inside() })
    return pluralStringResource(R.plurals.plan_still_planned, names.size, text)
}

/**
 * A day without a workout, and what comes next. On time off also what is `left` of its workouts.
 */
@Composable
private fun Free(training: PlanTraining, today: LocalDate, left: List<PlanDayWorkout>? = null) {
    val timeOff = training.day.timeOff
    val race = training.day.race
    when {
        race != null -> {
            Title(race.name)
            About(range(race.firstDay, race.lastDay, today))
        }
        timeOff != null -> {
            Title(timeOff.name)
            About(timeOffUntil(timeOff.name, timeOff.lastDay, today))
            left?.let { stillPlanned(it) }?.let { Strong(it) }
        }
        training.week.state is PlanWeekState.InPlan -> {
            Title(stringResource(R.string.plan_rest_today))
            training.next?.let { About(it.text(today)) }
        }
        else -> {
            Title(stringResource(R.string.plan_no_weeks_now))
            training.next?.let { About(it.text(today)) }
        }
    }
}

/** What is done and planned of the week, or what is planned while it has no goal. */
@Composable
private fun WeekLine(number: PlanNumber, bars: PlanBars) {
    val bar = bars.of(number)
    val goal = bar.goal ?: bar.all
    if (goal == 0u) return
    val done = number.valueText(bar.done ?: 0u, bar.lacksDone && bar.done != null)
    val whole = number.valueText(goal, bar.goal == null && bar.lacksSome)
    val text = stringResource(R.string.plan_of_this_week, done, whole.inside())
    val words =
        @Composable {
            Text(
                buildAnnotatedString {
                    append(text)
                    val at = text.indexOf(done)
                    addStyle(
                        SpanStyle(Palette.text, fontWeight = FontWeight.ExtraBold),
                        at,
                        at + done.length,
                    )
                },
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    if (isLargeFont()) {
        GoalBar(bar, ChartMark.bar, Modifier.padding(top = Space.tight))
        words()
    } else {
        Row(
            Modifier.padding(top = Space.tight),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GoalBar(bar, ChartMark.bar, Modifier.weight(1f))
            words()
        }
    }
    bars.goalBeside(number)?.let { Caption(it) }
}

@Composable
private fun NoPlan(hasNewAnswer: Boolean, onOpen: () -> Unit, onSetUp: () -> Unit) {
    HuginCard(onClick = onOpen) {
        TopRow(hasNewAnswer)
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Title(stringResource(R.string.plan_none))
                About(stringResource(R.string.plan_start_with_usual))
            }
            if (!isLargeFont()) SmallWeek(Sample, null, hasLetters = false, isSample = true)
        }
        MainButton(
            stringResource(R.string.plan_set_up),
            onSetUp,
            Modifier.padding(top = Space.tight),
        )
    }
}

private val Sample = SampleShares.mapIndexed { index, share ->
    PlanColumn(
        day = LocalDate.ofEpochDay(index.toLong()),
        parts =
            if (share == 0.0) listOf()
            else
                listOf(
                    PlanColumnPart(
                        workout = null,
                        kind = PlanWorkoutKind.OTHER,
                        isHard = false,
                        isRace = false,
                        isLong = false,
                        state = PlanPartState.PLANNED,
                        minutes = 0u,
                        isGuess = true,
                        metres = null,
                        share = share,
                        movedShare = 0.0,
                    )
                ),
        race = null,
        timeOff = null,
        note = null,
        minutes = null,
        metres = null,
        isLeast = false,
    )
}

/** The way to the coach once a week is to be looked back at. */
@Composable
fun ReviewRow(onOpen: () -> Unit, onDismiss: () -> Unit) {
    HuginCard(
        onClick = onOpen,
        contentPadding = PaddingValues(start = Space.card, top = Space.tight, bottom = Space.tight),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painterResource(R.drawable.ic_coach),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.accent,
            )
            Text(
                stringResource(R.string.coach_review),
                Modifier.weight(1f),
                style = MaterialTheme.typography.bodyLarge,
            )
            IconButton(onDismiss) {
                Icon(
                    painterResource(R.drawable.ic_close),
                    stringResource(R.string.coach_review_dismiss),
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
            }
        }
    }
}
