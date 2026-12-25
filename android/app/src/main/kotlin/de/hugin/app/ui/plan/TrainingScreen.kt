package de.hugin.app.ui.plan

import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import de.hugin.app.Core
import de.hugin.app.Page
import de.hugin.app.ui.components.MovingScreens
import de.hugin.app.ui.components.weekPage
import de.hugin.app.words
import de.hugin.bridge.PlanWeekSize
import de.hugin.bridge.dayAt
import java.io.Serializable
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime

/** What is open over the week. */
sealed interface TrainingPage : Page {
    data object Week : TrainingPage

    data object Season : TrainingPage

    data class Details(val monday: LocalDate) : TrainingPage

    data class Resize(val monday: LocalDate, val size: PlanWeekSize) : TrainingPage

    data class Goals(val monday: LocalDate) : TrainingPage

    data object UsualWeeks : TrainingPage

    /** [id] is null for the usual week, also for the first. */
    data class UsualWeek(val id: String?, val isNew: Boolean = false) : TrainingPage

    data class Add(val day: LocalDate) : TrainingPage

    data class EditWorkout(val id: String) : TrainingPage

    data class EditDate(val id: String) : TrainingPage
}

/** What lies over a page. */
sealed interface TrainingSheet : Serializable {
    data class Workout(val id: String, val day: LocalDate) : TrainingSheet

    data class Move(val id: String) : TrainingSheet

    /** The climbing of the activity [id] on a treadmill. */
    data class Climb(val id: Long) : TrainingSheet
}

/** What the pages lead to. */
data class TrainingActions(
    val changes: PlanChanges,
    val onOpen: (TrainingPage) -> Unit,
    val onSheet: (TrainingSheet) -> Unit,
    val onShowDay: (LocalDate) -> Unit,
    val onBack: () -> Unit,
    val onImport: () -> Unit,
    val onOpenCoach: (week: LocalDate) -> Unit,
    val onOpenFood: () -> Unit,
)

val LastDay: LocalDate = LocalDate.of(2100, 12, 31)

/**
 * The week of [day] as columns, or this one opened at today. When it [setsUp] a plan the usual week
 * is open over it, else the [workout] of that day. Over it the season and what changes the plan.
 * [onPage] says which page is open, in fixed words.
 */
@Composable
fun TrainingScreen(
    core: Core,
    now: LocalDateTime,
    day: LocalDate?,
    setsUp: Boolean,
    workout: String?,
    onPage: (String) -> Unit,
    onBack: () -> Unit,
    onImport: () -> Unit,
    onOpenCoach: (week: LocalDate) -> Unit,
    onOpenFood: () -> Unit,
) {
    val today = dayAt(now)
    val thisWeek = weekPage(today)
    val pager = rememberPagerState(weekPage(day ?: today)) { weekPage(LastDay) + 1 }
    // Other weeks open with the same one.
    var weekday by rememberSaveable { mutableStateOf((day ?: today).dayOfWeek) }
    var lastToday by rememberSaveable { mutableStateOf(today) }
    LaunchedEffect(today) {
        // Today stays today when a new day begins.
        val last = lastToday
        if (today != last && weekday == last.dayOfWeek && pager.currentPage == weekPage(last)) {
            weekday = today.dayOfWeek
            pager.requestScrollToPage(thisWeek)
        }
        lastToday = today
    }
    var stack by rememberSaveable {
        mutableStateOf(
            listOfNotNull(TrainingPage.Week, TrainingPage.UsualWeek(null).takeIf { setsUp })
        )
    }
    var sheet by rememberSaveable {
        mutableStateOf<TrainingSheet?>(
            if (workout == null || day == null) null else TrainingSheet.Workout(workout, day)
        )
    }
    val snackbar = remember { SnackbarHostState() }
    val changes = rememberPlanChanges(core, snackbar)
    val back = { if (stack.size > 1) stack = stack.dropLast(1) else onBack() }
    val actions =
        TrainingActions(
            changes,
            onOpen = { if (stack.last() != it) stack = stack + it },
            onSheet = { sheet = it },
            onShowDay = {
                weekday = it.dayOfWeek
                pager.requestScrollToPage(weekPage(it))
                stack = listOf(TrainingPage.Week)
            },
            onBack = back,
            onImport,
            onOpenCoach,
            onOpenFood,
        )
    val states = rememberSaveableStateHolder()
    val proposed = changes.proposed
    val page = if (proposed == null) stack.last().words() else "Before and after"
    LaunchedEffect(page) { onPage("Training: $page") }
    MovingScreens(
        proposed ?: stack.last(),
        previous = if (proposed != null) stack.last() else stack.getOrNull(stack.size - 2),
        onBack = { if (changes.proposed != null) changes.proposed = null else back() },
        id = { if (it is ProposedChange) "proposed" else it.toString() },
        direction = { from, to ->
            val depth = { page: Any -> stack.indexOf(page).takeIf { it >= 0 } ?: stack.size }
            if (depth(to) < depth(from)) -1 else 1
        },
    ) { page ->
        if (page is ProposedChange) {
            ProposedScreen(page, changes, today)
            return@MovingScreens
        }
        val content =
            @Composable {
                Page(
                    core,
                    page as TrainingPage,
                    now,
                    pager,
                    weekday,
                    { weekday = it },
                    snackbar,
                    // One that has been left leads nowhere, such as that of a deleted workout.
                    actions.copy(onBack = { if (page == stack.last()) back() }),
                )
            }
        // How far they were scrolled, while something is open over them.
        if (page == TrainingPage.Week || page == TrainingPage.Season) {
            states.SaveableStateProvider(page.toString(), content)
        } else content()
    }
    val open = sheet
    // One that leads to another closes after that is open.
    val close = { if (sheet == open) sheet = null }
    when (open) {
        null -> {}
        is TrainingSheet.Workout ->
            key(open.id) { WorkoutSheet(core, open.id, open.day, now, actions, close) }
        is TrainingSheet.Move -> key(open.id) { MoveSheet(core, open.id, now, changes, close) }
        is TrainingSheet.Climb -> key(open.id) { ClimbSheet(core, open.id, close) }
    }
}

@Composable
private fun Page(
    core: Core,
    page: TrainingPage,
    now: LocalDateTime,
    pager: PagerState,
    weekday: DayOfWeek,
    onPickWeekday: (DayOfWeek) -> Unit,
    snackbar: SnackbarHostState,
    actions: TrainingActions,
) {
    val today = dayAt(now)
    when (page) {
        TrainingPage.Week -> WeekScreen(core, now, pager, weekday, onPickWeekday, snackbar, actions)
        TrainingPage.Season -> SeasonScreen(core, today, snackbar, actions)
        is TrainingPage.Details -> WeekDetailsScreen(core, page.monday, now, snackbar, actions)
        is TrainingPage.Resize -> ResizeScreen(core, page.monday, page.size, today, actions)
        is TrainingPage.Goals -> GoalsScreen(core, page.monday, now, actions)
        TrainingPage.UsualWeeks -> UsualWeeksScreen(core, snackbar, actions)
        is TrainingPage.UsualWeek -> UsualWeekScreen(core, page.id, page.isNew, today, actions)
        is TrainingPage.Add -> AddScreen(core, page.day, now, actions)
        is TrainingPage.EditWorkout -> EditWorkoutScreen(core, page.id, today, actions)
        is TrainingPage.EditDate -> EditDateScreen(core, page.id, now, actions)
    }
}
