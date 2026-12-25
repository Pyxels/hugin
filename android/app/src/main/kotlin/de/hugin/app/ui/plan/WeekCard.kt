package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import de.hugin.app.R
import de.hugin.app.ui.checkins.color
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.QuietButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.PlanBars
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanDayAction
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanStatus
import de.hugin.bridge.PlanStatusAction
import de.hugin.bridge.PlanStatusKind
import de.hugin.bridge.PlanTraining
import de.hugin.bridge.PlanTrainingWeek
import de.hugin.bridge.PlanWeekDraft
import de.hugin.bridge.PlanWeekSize
import de.hugin.bridge.PlanWeekSource
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.showPlanNumber
import java.time.LocalDate

/** Whether anything can be said of its days. */
val PlanTrainingWeek.hasDays: Boolean
    get() = state is PlanWeekState.InPlan || columns.any { it.parts.isNotEmpty() }

/** Whether nothing is planned or done in it. */
val PlanTrainingWeek.isEmpty: Boolean
    get() = columns.all { it.parts.isEmpty() }

/** The week with its hours or km, its days if it [hasColumns], and how it stands. */
@Composable
fun WeekCard(
    training: PlanTraining,
    today: LocalDate,
    hasColumns: Boolean,
    onThisWeek: () -> Unit,
    onPickDay: (LocalDate) -> Unit,
    actions: TrainingActions,
) {
    val week = training.week
    val state = week.state
    val onDetails = { actions.onOpen(TrainingPage.Details(week.monday)) }
    HuginCard(contentPadding = PaddingValues(horizontal = Space.gap, vertical = Space.gap)) {
        WeekTitle(week, today, onThisWeek)
        val inPlan = state as? PlanWeekState.InPlan
        val bars = week.bars
        val sides = Modifier.padding(horizontal = Space.tight)
        if (inPlan != null && bars != null) {
            week.number?.let {
                Hours(it, bars, inPlan.draft, sides, onDetails) {
                    actions.onOpen(TrainingPage.Goals(week.monday))
                }
            }
        } else {
            OutsidePlan(state, week.monday, actions, sides)
        }
        if (hasColumns && week.hasDays) {
            WeekColumns(week.columns, today, training.day.day, onPickDay, week.moves)
        }
        if (inPlan == null) return@HuginCard
        val look = training.statusLook(today)
        if (look == null && week.number == null) {
            HorizontalDivider(sides, color = Palette.track)
            StatusRow(
                quiet(R.drawable.ic_note, stringResource(R.string.plan_week_details), null),
                onDetails,
                sides,
            )
        }
        if (look != null) {
            HorizontalDivider(sides, color = Palette.track)
            StatusRow(look, onDetails, sides)
            week.status?.let { Extra(it, training, actions, sides) }
        }
        val hasNoteAbove = today in week.monday..week.monday.plusDays(6) && !isLargeFont()
        if (!hasNoteAbove)
            inPlan.draft.note?.let { NoteRow(it, sides.padding(vertical = Space.tight)) }
    }
}

/** The days, with the note or the way back to this week. [WeekArrows] lie beside them. */
@Composable
private fun WeekTitle(
    week: PlanTrainingWeek,
    today: LocalDate,
    onThisWeek: () -> Unit,
) {
    val isThisWeek = today in week.monday..week.monday.plusDays(6)
    val range = weekRange(week.monday, today)
    val note = (week.state as? PlanWeekState.InPlan)?.draft?.note
    Column(
        Modifier.fillMaxWidth()
            .padding(horizontal = Space.touchTarget + Space.tight)
            .then(
                if (isThisWeek) Modifier
                else
                    Modifier.clip(MaterialTheme.shapes.small)
                        .clickable(role = Role.Button, onClick = onThisWeek)
            )
            .heightIn(min = Space.touchTarget),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            when {
                !isThisWeek -> range
                isLargeFont() -> stringResource(R.string.plan_this_week)
                else -> stringResource(R.string.plan_this_week_range, range)
            },
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.titleMedium,
        )
        if (!isThisWeek) {
            Text(
                stringResource(R.string.plan_back_to_this_week),
                color = Palette.accent,
                textAlign = TextAlign.Center,
                style = MaterialTheme.typography.labelLarge,
            )
        } else if (note != null || isLargeFont()) {
            Text(
                if (isLargeFont()) range else note.orEmpty(),
                color = Palette.muted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.titleSmall,
            )
        }
    }
}

/**
 * Turn the week, as far as one [hasPrevious] or [hasNext]. They stand still over the weeks that
 * move, for every one of several fast taps.
 */
@Composable
fun WeekArrows(
    onTurn: (weeks: Int) -> Unit,
    modifier: Modifier = Modifier,
    hasPrevious: Boolean = true,
    hasNext: Boolean = true,
) {
    Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Turn(R.drawable.ic_chevron_left, R.string.plan_week_previous, hasPrevious) { onTurn(-1) }
        Turn(R.drawable.ic_chevron_right, R.string.plan_week_next, hasNext) { onTurn(1) }
    }
}

@Composable
private fun Turn(
    @DrawableRes icon: Int,
    @StringRes text: Int,
    isEnabled: Boolean = true,
    onClick: () -> Unit,
) {
    IconButton(onClick, Modifier.size(Space.touchTarget), isEnabled) {
        Icon(painterResource(icon), stringResource(text), Modifier.size(IconSize.small))
    }
}

/** 57 min of 5 h 30 and the climbing, or 8 km done and the goal; a tap says more. */
@Composable
private fun Hours(
    number: PlanNumber,
    bars: PlanBars,
    draft: PlanWeekDraft,
    modifier: Modifier,
    onClick: () -> Unit,
    onSetGoal: () -> Unit,
) {
    val bar = bars.of(number)
    val goal = bar.goal
    // Before a week begins what is planned says more than that nothing is done.
    val done = bar.done
    Column(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Radius.barEnd))
            .clickable(role = Role.Button, onClick = onClick),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        StartAndEnd(
            Modifier.fillMaxWidth(),
            end = {
                val climb = bars.climb
                val metres = climb.goal
                val hours = bars.goalBeside(number)
                if (hours != null) {
                    Caption(hours)
                } else if (goal == null && number == PlanNumber.WEEK_MINUTES) {
                    TextButton(onSetGoal, contentPadding = PaddingValues()) {
                        Text(stringResource(R.string.plan_set_goal))
                    }
                } else if (metres != null && done != null && !isLargeFont()) {
                    Caption(
                        stringResource(
                            R.string.plan_climb_of,
                            showPlanNumber(PlanNumber.WEEK_CLIMB, climb.done ?: 0u).short(),
                            PlanNumber.WEEK_CLIMB.valueText(metres),
                        )
                    )
                }
            },
        ) {
            val (value, about) =
                when {
                    done == null && goal != null && bar.planned == 0u ->
                        goal to stringResource(R.string.plan_goal_word)
                    done == null ->
                        bar.planned to
                            if (goal == null || goal == bar.planned)
                                stringResource(R.string.plan_planned_word)
                            else
                                stringResource(
                                    R.string.plan_planned_of,
                                    number.valueText(goal),
                                )
                    goal != null ->
                        done to
                            stringResource(
                                R.string.plan_of,
                                number.valueText(goal),
                            )
                    else -> done to stringResource(R.string.plan_done_word)
                }
            val isLeast = if (done == null) bar.planned > 0u && bar.lacksSome else bar.lacksDone
            if (done == null && value == 0u && bar.lacksSome) {
                BigNumber(stringResource(R.string.plan_no_times), about = "")
            } else {
                BigNumber(number.valueText(value, isLeast), about)
            }
        }
        GoalBar(bar, ChartMark.barLarge)
        val marks =
            listOfNotNull(
                R.string.plan_easy_week.takeIf { draft.isLighter },
                R.string.plan_big_week.takeIf { draft.isKey },
            )
        if (marks.isNotEmpty() && done != null) {
            Caption(marks.map { stringResource(it) }.joinToString(DOT))
        }
    }
}

/** A number with what it is of, below it where that does not fit. */
@Composable
fun BigNumber(value: String, about: String, modifier: Modifier = Modifier) {
    FlowRow(
        modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        // Asks for its whole width, so what does not fit beside it goes below.
        Text(
            value,
            Modifier.alignByBaseline().width(IntrinsicSize.Max),
            style = MaterialTheme.typography.headlineSmall,
        )
        Text(
            about,
            Modifier.alignByBaseline(),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
    }
}

/** Where the plan lies, and the way there. */
@Composable
private fun OutsidePlan(
    state: PlanWeekState,
    monday: LocalDate,
    actions: TrainingActions,
    modifier: Modifier,
) {
    val changes = actions.changes
    val texts = changes.texts
    Column(
        modifier.ignoringTapsAfter(state to changes.isWriting, SETTLE_MILLIS),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        val (text, action) =
            when (state) {
                is PlanWeekState.InPlan -> return
                is PlanWeekState.NoPlan -> R.string.plan_no_weeks to R.string.plan_set_up
                is PlanWeekState.BeforePlan -> R.string.plan_before to R.string.plan_show_first
                is PlanWeekState.Gap -> R.string.plan_gap to R.string.plan_put_back
                is PlanWeekState.AfterPlan -> R.string.plan_after to R.string.plan_add_week
            }
        val day =
            when (state) {
                is PlanWeekState.BeforePlan -> state.firstMonday.withWeekday()
                is PlanWeekState.AfterPlan -> state.lastSunday.withWeekday()
                else -> ""
            }
        Text(stringResource(text, day), style = MaterialTheme.typography.titleMedium)
        val race = (state as? PlanWeekState.AfterPlan)?.race
        if (race != null) FillUntilButton(race, changes)
        else
            MainButton(
                stringResource(action),
                {
                    when (state) {
                        is PlanWeekState.InPlan -> {}
                        is PlanWeekState.NoPlan -> actions.onOpen(TrainingPage.UsualWeek(null))
                        is PlanWeekState.BeforePlan -> actions.onShowDay(state.firstMonday)
                        is PlanWeekState.Gap ->
                            changes.make(
                                PlanChange.SaveWeek(monday, EmptyWeek),
                                texts.getString(R.string.plan_week_added),
                            )
                        is PlanWeekState.AfterPlan ->
                            changes.make(
                                PlanChange.AddWeek,
                                texts.getString(R.string.plan_week_added),
                                onDone = { actions.onShowDay(state.lastSunday.plusDays(1)) },
                            )
                    }
                },
                enabled = !changes.isWriting,
            )
    }
}

val EmptyWeek =
    PlanWeekDraft(
        minutes = null,
        climb = null,
        longest = null,
        phase = null,
        note = null,
        isKey = false,
        isLighter = false,
        source = PlanWeekSource.Usual,
    )

/** An icon in a circle, what it says and why. */
@Composable
fun StatusRow(look: StatusLook, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier
            .fillMaxWidth()
            .clip(MaterialTheme.shapes.small)
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CircleIcon(look.icon, IconSize.mark, look.color, look.tint)
        Column(Modifier.weight(1f)) {
            Text(look.title, style = MaterialTheme.typography.titleMedium)
            look.text?.let { Caption(it) }
        }
        Chevron()
    }
}

@Composable
fun Chevron() {
    Icon(
        painterResource(R.drawable.ic_chevron_right),
        contentDescription = null,
        Modifier.size(IconSize.small),
        tint = Palette.muted,
    )
}

@Composable
private fun NoteRow(note: String, modifier: Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
        Icon(
            painterResource(R.drawable.ic_note),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = Palette.muted,
        )
        About(note)
    }
}

/** What some states show below their row: a scale, or the one button that helps. */
@Composable
private fun Extra(
    status: PlanStatus,
    training: PlanTraining,
    actions: TrainingActions,
    modifier: Modifier,
) {
    val changes = actions.changes
    val texts = changes.texts
    val monday = training.week.monday
    Column(
        // The next missed one can take the place of the one that is done now.
        modifier.ignoringTapsAfter(status to changes.isWriting, SETTLE_MILLIS),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        if (status.kind is PlanStatusKind.TooFast) training.load?.let { LoadScale(it) }
        when (val action = status.action) {
            is PlanStatusAction.EaseWeek -> {
                val goal = training.week.bars?.minutes?.goal
                MainButton(
                    stringResource(R.string.plan_ease_week),
                    { actions.onOpen(TrainingPage.Resize(monday, PlanWeekSize.EASIER)) },
                    about =
                        goal?.let {
                            stringResource(
                                R.string.plan_range,
                                PlanNumber.WEEK_MINUTES.valueText(it),
                                PlanNumber.WEEK_MINUTES.valueText(action.minutes),
                            )
                        },
                )
            }
            is PlanStatusAction.FillUsualWeek ->
                MainButton(
                    stringResource(R.string.plan_use_usual_week),
                    {
                        changes.make(
                            PlanChange.FillWeek(monday),
                            texts.getString(R.string.plan_week_filled),
                        )
                    },
                    enabled = !changes.isWriting,
                )
            is PlanStatusAction.SetUpUsualWeek ->
                MainButton(
                    stringResource(R.string.plan_set_up),
                    { actions.onOpen(TrainingPage.UsualWeek(null)) },
                )
            is PlanStatusAction.MarkDone -> {
                // The bar below has it for the chosen day.
                val missed =
                    training.week.missed.map { it.workout }.find { it.id == action.workout }
                if (missed != null && training.day.workouts.none { it.workout.id == missed.id }) {
                    QuietButton(
                        stringResource(R.string.plan_did_it),
                        { changes.act(PlanDayAction.MARK_DONE, missed) },
                        Modifier.fillMaxWidth(),
                        about = missed.title(),
                        enabled = !changes.isWriting,
                    )
                }
            }
            is PlanStatusAction.Ease,
            is PlanStatusAction.StopMakingUp,
            is PlanStatusAction.SetGoal,
            null -> {}
        }
    }
}
