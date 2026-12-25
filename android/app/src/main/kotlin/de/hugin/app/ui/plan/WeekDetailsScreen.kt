package de.hugin.app.ui.plan

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.QuietButton
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.duration
import de.hugin.app.ui.long
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanBar
import de.hugin.bridge.PlanBars
import de.hugin.bridge.PlanDayAction
import de.hugin.bridge.PlanEasyShare
import de.hugin.bridge.PlanGrowth
import de.hugin.bridge.PlanLoad
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanTrainingWeek
import de.hugin.bridge.PlanWeekDraft
import de.hugin.bridge.PlanWeekSize
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.TrainingDay
import java.time.LocalDate
import java.time.LocalDateTime

/** The goals of a week, what was missed, how the load grows, and what changes the whole week. */
@Composable
fun WeekDetailsScreen(
    core: Core,
    monday: LocalDate,
    now: LocalDateTime,
    snackbar: SnackbarHostState,
    actions: TrainingActions,
) {
    val today = now.toLocalDate()
    val loaded =
        core.query(monday, now) { it.planTraining(monday, now) to it.lastPlanChange(today) }?.value
    val isThisWeek = today in monday..monday.plusDays(6)
    PlanPage(
        if (isThisWeek) stringResource(R.string.plan_this_week) else weekRange(monday, today),
        actions.onBack,
        about = if (isThisWeek) weekRange(monday, today) else null,
        snackbar = snackbar,
    ) {
        val (training, lastChange) = loaded ?: return@PlanPage
        val week = training?.week ?: return@PlanPage
        val state = week.state as? PlanWeekState.InPlan ?: return@PlanPage
        val bars = week.bars ?: return@PlanPage
        GoalsCard(bars, state.draft, week, actions)
        if (week.missed.isNotEmpty()) MissedCard(week, actions)
        if (training.load != null && isThisWeek || week.easyShare != null) {
            HuginCard {
                training.load?.takeIf { isThisWeek }?.let { Load(it) }
                week.easyShare?.let { EasyShare(it) }
            }
        }
        if (week.calories.isNotEmpty()) CaloriesRow(week.calories, actions.onOpenFood)
        LineButton(
            stringResource(R.string.plan_edit_goals),
            { actions.onOpen(TrainingPage.Goals(monday)) },
            Modifier.fillMaxWidth(),
        )
        lastChange?.let {
            LineButton(
                it.name?.let { name -> stringResource(R.string.plan_undo_named, name) }
                    ?: stringResource(R.string.plan_undo_last),
                { actions.changes.undoLast(it.id) },
                // The next tap would undo the one before it.
                Modifier.fillMaxWidth()
                    .ignoringTapsAfter(it.id to actions.changes.isWriting, SETTLE_MILLIS),
                enabled = !actions.changes.isWriting,
            )
        }
    }
}

/** A page over the week, with its [title] and what is [about] it, and [bottom] below the rest. */
@Composable
fun PlanPage(
    title: String,
    onBack: () -> Unit,
    isForm: Boolean = false,
    about: String? = null,
    snackbar: SnackbarHostState? = null,
    scroll: ScrollState = rememberScrollState(),
    header: @Composable RowScope.() -> Unit = {},
    bottom: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Scaffold(
        snackbarHost = { snackbar?.let { SnackbarHost(it) } },
        bottomBar = {
            bottom?.let {
                Box(
                    Modifier.fillMaxWidth()
                        .background(Palette.ground)
                        .navigationBarsPadding()
                        .imePadding()
                        .padding(horizontal = Space.screen, vertical = Space.gap)
                ) {
                    it()
                }
            }
        },
    ) { padding ->
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding)
                .imePadding()
                .verticalScroll(scroll)
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            if (isForm) {
                CloseHeader(title, onBack, header)
                about?.let { About(it) }
            } else SubHeader(title, onBack, about, header)
            content()
        }
    }
}

@Composable
private fun CloseHeader(title: String, onClose: () -> Unit, end: @Composable RowScope.() -> Unit) {
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RoundButton(R.drawable.ic_close, stringResource(R.string.cancel), onClose)
        Text(
            title,
            Modifier.weight(1f).semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        end()
    }
}

@Composable
private fun GoalsCard(
    bars: PlanBars,
    draft: PlanWeekDraft,
    week: PlanTrainingWeek,
    actions: TrainingActions,
) {
    HuginCard {
        val longest = week.columns.filter { it.parts.any { part -> part.isLong } }
        week.number?.let { number ->
            Goal(number, bars.of(number))
            bars.goalBeside(number)?.let { goal ->
                // What was done has a time, whatever the plan says.
                if ((bars.minutes.done ?: 0u) > 0u) Goal(PlanNumber.WEEK_MINUTES, bars.minutes)
                else Caption(goal, Modifier.padding(bottom = Space.gap))
            }
        }
        if (week.isHeldByRace) {
            Caption(
                stringResource(R.string.plan_held_by_race),
                Modifier.padding(bottom = Space.gap),
            )
        }
        Goal(PlanNumber.WEEK_CLIMB, bars.climb)
        Goal(PlanNumber.WEEK_LONGEST, bars.longest, longest.singleOrNull()?.day)
        week.hints.forEach { Caption(it.text()) }
        draft.note?.let { About(it) }
        if (week.canBeFilled && draft.minutes != null) {
            val resize =
                listOf(
                    R.string.plan_less_time to PlanWeekSize.LESS,
                    R.string.plan_easy_week to PlanWeekSize.EASY,
                    R.string.plan_big_week to PlanWeekSize.BIG,
                )
            val button =
                @Composable { text: Int, size: PlanWeekSize, modifier: Modifier ->
                    QuietButton(
                        stringResource(text),
                        { actions.onOpen(TrainingPage.Resize(week.monday, size)) },
                        modifier,
                    )
                }
            if (isLargeFont()) {
                resize.forEach { (text, size) -> button(text, size, Modifier.fillMaxWidth()) }
            } else {
                Row(
                    Modifier.padding(top = Space.tight).height(IntrinsicSize.Min),
                    horizontalArrangement = Arrangement.spacedBy(Space.gap),
                ) {
                    resize.forEach { (text, size) ->
                        button(text, size, Modifier.weight(1f).fillMaxHeight())
                    }
                }
            }
        }
    }
}

/** What is done of a goal, and what it comes to with what is planned. */
@Composable
private fun Goal(number: PlanNumber, bar: PlanBar, day: LocalDate? = null) {
    val goal = bar.goal
    val done = bar.done
    if (goal == null && done == null && bar.planned == 0u) return
    Column(
        Modifier.padding(bottom = Space.gap).semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        StartAndEnd(
            Modifier.fillMaxWidth(),
            end = {
                // Nobody knows more than the goal.
                val isOnlyGoal = done == null && bar.planned == 0u && bar.lacksSome
                ValueOf(
                    when {
                        goal != null && isOnlyGoal -> number.valueText(goal)
                        done != null -> number.valueText(done, bar.lacksDone)
                        else -> number.valueText(bar.planned, bar.lacksSome)
                    },
                    when {
                        isOnlyGoal -> stringResource(R.string.plan_goal_word)
                        goal != null -> stringResource(R.string.plan_of, number.valueText(goal))
                        done != null -> stringResource(R.string.plan_done_word)
                        else -> stringResource(R.string.plan_planned_word)
                    },
                )
            },
        ) {
            Label(stringResource(number.label))
        }
        GoalBar(bar, ChartMark.barLarge)
        if (bar.planned > 0u && done != null) {
            val all = number.valueText(bar.all)
            Caption(
                when {
                    bar.lacksSome -> stringResource(R.string.plan_with_planned_least, all)
                    day != null ->
                        stringResource(
                            R.string.plan_planned_on,
                            number.valueText(bar.planned),
                            day.dayOfWeek.long(),
                        )
                    else -> stringResource(R.string.plan_with_planned, all)
                }
            )
        }
    }
}

/** What was missed, where it went or why it did not, and the way back. */
@Composable
private fun MissedCard(week: PlanTrainingWeek, actions: TrainingActions) {
    HuginCard {
        week.missed.forEachIndexed { index, missed ->
            StartAndEnd(
                Modifier.fillMaxWidth(),
                end = {
                    if (index == 0 && week.moves.isNotEmpty()) {
                        LineButton(
                            stringResource(R.string.plan_undo_move),
                            {
                                actions.changes.act(PlanDayAction.STOP_MAKING_UP, missed.workout)
                            },
                            Modifier.padding(start = Space.gap),
                            enabled = !actions.changes.isWriting,
                        )
                    }
                },
            ) {
                val day = missed.workout.draft.day
                Text(
                    stringResource(R.string.plan_day_missed, day.dayOfWeek.long()),
                    style = MaterialTheme.typography.titleMedium,
                )
                About(missed.workout.withSize())
            }
            MissedTime(missed)
        }
        if (week.heldBack.isNotEmpty()) {
            week.heldBack.forEach { Caption(it.text()) }
        }
    }
}

@Composable
private fun Load(load: PlanLoad) {
    StartAndEnd(
        Modifier.fillMaxWidth(),
        end = {
            Text(
                stringResource(R.string.plan_load_times, load.ratio),
                Modifier.padding(start = Space.gap),
                color = Palette.muted,
                style = MaterialTheme.typography.titleSmall,
            )
        },
    ) {
        Text(
            stringResource(
                when (load.growth) {
                    PlanGrowth.STEADY -> R.string.plan_load_is_steady
                    PlanGrowth.RISING -> R.string.plan_load_is_rising
                    PlanGrowth.TOO_FAST -> R.string.plan_status_too_fast
                }
            ),
            style = MaterialTheme.typography.titleMedium,
        )
    }
    LoadScale(load)
}

/** How much of the time on foot was easy, with a line at the least there should be. */
@Composable
private fun EasyShare(share: PlanEasyShare) {
    FlowRow(
        Modifier.fillMaxWidth().padding(top = Space.tight),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            stringResource(
                if (share.isMostlyEasy) R.string.plan_mostly_easy else R.string.plan_too_hard
            ),
            style = MaterialTheme.typography.titleMedium,
        )
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            listOf(
                    Triple(share.easy, Palette.effortEasy, R.string.plan_effort_easy),
                    Triple(share.medium, Palette.effortMedium, R.string.plan_effort_medium),
                    Triple(share.hard, Palette.effortHard, R.string.plan_effort_hard),
                )
                .filter { (zones) -> zones.minutes > 0u }
                .forEach { (zones, color, text) ->
                    BarKey(color, stringResource(text, duration(zones.minutes)))
                }
        }
    }
    SplitBar(
        listOf(
            share.easy.share to Palette.effortEasy,
            share.medium.share to Palette.effortMedium,
            share.hard.share to Palette.effortHard,
        ),
        ChartMark.barLarge,
        mark = share.goal,
    )
    Caption(stringResource(R.string.plan_easy_goal, share.goal * 100))
}

/** Saturday +350 kcal */
@Composable
private fun CaloriesRow(days: List<TrainingDay>, onOpenFood: () -> Unit) {
    HuginCard(onClick = onOpenFood) {
        Row(
            Modifier.heightIn(min = IconSize.circleSmall),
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
                days.text(),
                Modifier.weight(1f),
                style = MaterialTheme.typography.bodyLarge,
            )
            Label(stringResource(R.string.food))
            Chevron()
        }
    }
}

/** Saturday +350 kcal, or Sat +310 kcal, Sun +50 kcal */
@Composable
fun List<TrainingDay>.text(): String =
    map {
            val day = it.day.dayOfWeek
            stringResource(
                R.string.training_of_day,
                if (size == 1) day.long() else day.short(),
                stringResource(R.string.training_kcal, it.kcal.toDouble()),
            )
        }
        .joinToString()
