package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.PillButton
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.newMark
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Hugin
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanDayAction
import de.hugin.bridge.PlanTraining
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.dayAt
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime
import kotlinx.coroutines.launch

/** The season as a strip, a week to turn, its chosen day, and what can be done with that. */
@Composable
fun WeekScreen(
    core: Core,
    now: LocalDateTime,
    pager: PagerState,
    weekday: DayOfWeek,
    onPickWeekday: (DayOfWeek) -> Unit,
    snackbar: SnackbarHostState,
    actions: TrainingActions,
) {
    val today = dayAt(now)
    val overview = core.query(today) { it.planOverview(today) }?.value
    val monday = mondayOf(pager.currentPage)
    val day = monday.with(weekday)
    val shown = core.query(day, now) { it.planDay(day, now) }
    val hasNewAnswer = core.query { it.hasNewCoachAnswer() }?.value == true
    val scope = rememberCoroutineScope()
    fun turnTo(page: Int) {
        scope.launch { pager.animateScrollToPage(page, animationSpec = Motion.change()) }
    }
    Scaffold(
        bottomBar = {
            val (training, easier) = shown?.value ?: return@Scaffold
            val workout = training.day.workouts.singleOrNull() ?: return@Scaffold
            // Still that of the day before.
            if (training.day.day != day) return@Scaffold
            // They stand in its card then.
            if (isLargeFont() || workout.actions.isEmpty()) return@Scaffold
            ActionBar(workout, easier, actions)
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        if (overview == null || shown == null) return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(vertical = Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            val sides = Modifier.padding(horizontal = Space.screen)
            Box(sides) {
                SubHeader(stringResource(R.string.training), actions.onBack) {
                    val mark = Modifier.newMark(hasNewAnswer)
                    if (isLargeFont()) {
                        RoundButton(
                            R.drawable.ic_coach,
                            stringResource(R.string.coach),
                            { actions.onOpenCoach(monday) },
                            mark,
                        )
                    } else {
                        PillButton(stringResource(R.string.coach), modifier = mark) {
                            actions.onOpenCoach(monday)
                        }
                    }
                    RoundButton(
                        R.drawable.ic_plus,
                        stringResource(R.string.plan_add),
                        { actions.onOpen(TrainingPage.Add(day)) },
                    )
                }
            }
            if (shown.value == null) {
                NoPlanCard(actions, sides)
                return@Column
            }
            Box(sides) {
                SeasonCard(overview.items, shown.value.training.race, monday, today) {
                    actions.onOpen(TrainingPage.Season)
                }
            }
            Box(Modifier.semantics { isTraversalGroup = true }) {
                HorizontalPager(pager, key = { it }, verticalAlignment = Alignment.Top) { page ->
                    WeekPage(
                        core,
                        mondayOf(page).with(weekday),
                        now,
                        onThisWeek = {
                            onPickWeekday(today.dayOfWeek)
                            turnTo(weekPage(today))
                        },
                        onPickDay = { onPickWeekday(it.dayOfWeek) },
                        actions,
                        sides,
                    )
                }
                WeekArrows(
                    // The week it is on its way to, after several fast taps.
                    onTurn = { turnTo(pager.targetPage + it) },
                    sides.padding(horizontal = Space.gap).padding(top = Space.gap).semantics {
                        isTraversalGroup = true
                        traversalIndex = -1f
                    },
                )
            }
        }
    }
}

/** A day of the plan, and what its workout would be on a bad morning: 50 min, easy. */
data class DayOfPlan(val training: PlanTraining, val easier: PlanWorkoutDraft?)

fun Hugin.planDay(day: LocalDate, now: LocalDateTime): DayOfPlan? {
    val training = planTraining(day, now) ?: return null
    val tired =
        training.day.workouts.find {
            PlanDayAction.KEEP in it.actions && PlanDayAction.EASIER in it.actions
        } ?: return DayOfPlan(training, null)
    return DayOfPlan(training, easier(tired.workout.id, dayAt(now)))
}

fun Hugin.easier(workout: String, today: LocalDate): PlanWorkoutDraft? {
    val preview =
        try {
            tryPlanChange(PlanChange.MakeEasier(workout), today)
        } catch (_: BridgeException) {
            // As on a full phone. The button works without its size.
            return null
        }
    return preview.workouts.find { it.isProposed }?.after
}

/** A week with the day that is chosen in it. */
@Composable
private fun WeekPage(
    core: Core,
    day: LocalDate,
    now: LocalDateTime,
    onThisWeek: () -> Unit,
    onPickDay: (LocalDate) -> Unit,
    actions: TrainingActions,
    modifier: Modifier,
) {
    val today = dayAt(now)
    val (training, easier) = core.query(day, now) { it.planDay(day, now) }?.value ?: return
    val week = training.week
    val scope = rememberCoroutineScope()
    val dayCard = remember { BringIntoViewRequester() }
    val hasColumns = !areColumnsNarrow(Space.gap)
    val pick: (LocalDate) -> Unit = { picked ->
        onPickDay(picked)
        val column = week.columns.find { it.day == picked }
        val isFree =
            column != null &&
                column.parts.isEmpty() &&
                column.timeOff == null &&
                column.race == null
        val isInPlan = week.state is PlanWeekState.InPlan
        if (isFree && isInPlan && picked >= today) actions.onOpen(TrainingPage.Add(picked))
        else if (!hasColumns) scope.launch { dayCard.bringIntoView() }
    }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Space.gap)) {
        WeekCard(training, today, hasColumns, onThisWeek, pick, actions)
        Column(
            Modifier.bringIntoViewRequester(dayCard),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            DayCard(training, easier, today, actions)
        }
        // Today comes before the days, which then need the whole screen.
        if (!hasColumns && week.hasDays) {
            HuginCard(contentPadding = PaddingValues(Space.gap)) {
                DayList(week.columns, today, training.day.day, pick)
            }
        }
    }
}

/** Begins with the usual week. A plan can come from a file too. */
@Composable
private fun NoPlanCard(actions: TrainingActions, modifier: Modifier) {
    HuginCard(modifier) {
        Text(stringResource(R.string.plan_none), style = MaterialTheme.typography.headlineSmall)
        About(stringResource(R.string.plan_none_about))
        MainButton(
            stringResource(R.string.plan_set_up),
            { actions.onOpen(TrainingPage.UsualWeek(null)) },
            Modifier.padding(top = Space.gap),
        )
        LineButton(
            stringResource(R.string.plan_import),
            actions.onImport,
            Modifier.fillMaxWidth(),
        )
    }
}
