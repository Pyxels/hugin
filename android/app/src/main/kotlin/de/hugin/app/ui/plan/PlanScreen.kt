package de.hugin.app.ui.plan

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.MovingScreens
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanWeekDraft
import de.hugin.bridge.PlanWeekSource
import java.io.Serializable
import java.time.LocalDate
import kotlinx.coroutines.launch

/** What is open over the plan. The id is null for a new one, which starts on [day]. */
sealed interface PlanSheet : Serializable {
    val day: LocalDate

    data class Week(override val day: LocalDate) : PlanSheet

    data class Workout(val id: String?, override val day: LocalDate) : PlanSheet

    data class Date(val id: String?, override val day: LocalDate) : PlanSheet

    /** The climbing of the activity [id] on a treadmill. */
    data class Climb(val id: Long, override val day: LocalDate) : PlanSheet

    /** The question before the week is filled anew from [typicalWeek]. */
    data class Refill(override val day: LocalDate, val typicalWeek: String) : PlanSheet

    /** The question before this week no longer makes up for what was missed. */
    data class UndoAdapting(override val day: LocalDate) : PlanSheet
}

/** What the cards of the plan lead to. */
class PlanActions(
    val onOpen: (PlanSheet) -> Unit,
    val onShowWeek: (LocalDate) -> Unit,
    /** After the last week, or this week in a plan that has none or is over. */
    val onAddWeek: () -> Unit,
    /** The week of the day, which was removed from the middle of the plan. */
    val onPutBack: (LocalDate) -> Unit,
    val onOpenTypicalWeeks: () -> Unit,
    val onImport: () -> Unit,
)

val LastDay = LocalDate.of(2100, 12, 31)

/** One across a year change, whose title has two years. */
private val LongestWeek = LocalDate.of(2026, 12, 28)

/** What the plan shows, the weeks to turn first. */
private enum class PlanPart {
    Week,
    AllWeeks,
    TypicalWeeks,
}

private val EmptyWeek =
    PlanWeekDraft(
        null,
        null,
        null,
        null,
        null,
        isKey = false,
        isLighter = false,
        source = PlanWeekSource.Usual,
    )

/**
 * The weeks of the plan to turn, opened at this one, and over them the list of all or the typical
 * ones.
 */
@Composable
fun PlanScreen(
    core: Core,
    today: LocalDate,
    onBack: () -> Unit,
    onImport: () -> Unit,
    onOpenCoach: () -> Unit,
) {
    val thisWeek = weekPage(today)
    val pager = rememberPagerState(thisWeek) { weekPage(LastDay) + 1 }
    var lastWeek by rememberSaveable { mutableIntStateOf(thisWeek) }
    LaunchedEffect(thisWeek) {
        // This week stays this week when a new one begins.
        if (thisWeek != lastWeek && pager.currentPage == lastWeek) {
            pager.requestScrollToPage(thisWeek)
        }
        lastWeek = thisWeek
    }
    var part by rememberSaveable { mutableStateOf(PlanPart.Week) }
    var sheet by rememberSaveable { mutableStateOf<PlanSheet?>(null) }
    val states = rememberSaveableStateHolder()

    var shownByTap by remember { mutableStateOf<LocalDate?>(null) }
    fun showWeek(day: LocalDate) {
        shownByTap = day
        pager.requestScrollToPage(weekPage(day))
        part = PlanPart.Week
    }
    val addWeek = rememberAddWeek(core, today, onAdded = ::showWeek)
    val actions =
        PlanActions(
            onOpen = { sheet = it },
            onShowWeek = ::showWeek,
            onAddWeek = addWeek,
            onPutBack = { day ->
                core.send { it.changePlan(PlanChange.SaveWeek(day, EmptyWeek), today) }
            },
            onOpenTypicalWeeks = { part = PlanPart.TypicalWeeks },
            onImport = onImport,
        )

    val backToWeek = { part = PlanPart.Week }
    MovingScreens(
        part,
        previous = PlanPart.Week.takeIf { part != it },
        backToWeek,
        id = { it },
        direction = { _, to -> if (to == PlanPart.Week) -1 else 1 },
    ) {
        when (it) {
            // Keeps how far each week was scrolled while another part is open, and all weeks where
            // they were.
            PlanPart.Week ->
                states.SaveableStateProvider(it) {
                    Weeks(
                        core,
                        pager,
                        shownByTap,
                        today,
                        onBack,
                        onOpenList = { part = PlanPart.AllWeeks },
                        onOpenCoach,
                        actions,
                    )
                }
            PlanPart.AllWeeks ->
                states.SaveableStateProvider(it) { PlanWeeks(core, today, backToWeek, actions) }
            PlanPart.TypicalWeeks -> TypicalWeeksScreen(core, backToWeek)
        }
    }

    val close = { sheet = null }
    when (val open = sheet) {
        null -> {}
        is PlanSheet.Week -> WeekSheet(core, open.day, close)
        is PlanSheet.Refill ->
            DeleteDialog(
                stringResource(R.string.plan_refill_question, open.typicalWeek),
                onDelete = { core.send { it.changePlan(PlanChange.ReplaceOwn(open.day), today) } },
                close,
                action = stringResource(R.string.plan_refill),
            )
        is PlanSheet.UndoAdapting ->
            DeleteDialog(
                stringResource(R.string.plan_undo_adapting_question),
                onDelete = { core.send { it.changePlan(PlanChange.StopMakingUp, open.day) } },
                close,
                action = stringResource(R.string.plan_undo_adapting),
            )
        is PlanSheet.Workout ->
            key(open.id.orEmpty()) { WorkoutSheet(core, open.id, open.day, close) }
        is PlanSheet.Climb -> key(open.id) { ClimbSheet(core, open.id, close) }
        is PlanSheet.Date -> key(open.id.orEmpty()) { DateSheet(core, open.id, open.day, close) }
    }
}

@Composable
private fun Weeks(
    core: Core,
    pager: PagerState,
    shownByTap: LocalDate?,
    today: LocalDate,
    onBack: () -> Unit,
    onOpenList: () -> Unit,
    onOpenCoach: () -> Unit,
    actions: PlanActions,
) {
    Scaffold { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Box(Modifier.padding(Space.screen)) {
                SubHeader(stringResource(R.string.plan), onBack) {
                    RoundButton(
                        R.drawable.ic_coach,
                        stringResource(R.string.coach_ask),
                        onOpenCoach,
                    )
                    Button(
                        onOpenList,
                        Modifier.heightIn(min = Space.touchTarget),
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(Palette.surface, Palette.text),
                    ) {
                        Text(
                            stringResource(R.string.plan_all_weeks),
                            style = MaterialTheme.typography.labelLarge,
                        )
                    }
                }
            }
            WeekTitle(pager, mondayOf(pager.currentPage), today)
            HorizontalPager(
                pager,
                // A double tap must not reach what the next week has there.
                Modifier.weight(1f).ignoringTapsAfter(shownByTap, SETTLE_MILLIS),
                key = { it },
                // For the next week to be there when it is swiped in.
                beyondViewportPageCount = 1,
            ) { page ->
                PlanWeekPage(core, mondayOf(page), today, actions)
            }
        }
    }
}

/** The days of the shown week between the buttons that turn it. */
@Composable
private fun WeekTitle(pager: PagerState, monday: LocalDate, today: LocalDate) {
    val scope = rememberCoroutineScope()
    fun turnTo(page: Int) {
        scope.launch { pager.animateScrollToPage(page, animationSpec = Motion.change()) }
    }
    val thisWeek = weekPage(today)
    val isThisWeek = pager.currentPage == thisWeek
    Row(
        Modifier.fillMaxWidth()
            .padding(start = Space.screen, end = Space.screen, bottom = Space.gap),
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RoundButton(
            R.drawable.ic_chevron_left,
            stringResource(R.string.plan_week_previous),
            { turnTo(pager.currentPage - 1) },
            enabled = pager.currentPage > 0,
        )
        Column(
            Modifier.weight(1f)
                .clip(MaterialTheme.shapes.small)
                .clickable(enabled = !isThisWeek, role = Role.Button) { turnTo(thisWeek) }
                .heightIn(min = Space.touchTarget),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Box(contentAlignment = Alignment.BottomCenter) {
                val style = MaterialTheme.typography.titleMedium
                // Takes the room of the longest title, or the weeks would move while they are
                // turned.
                Text(
                    range(LongestWeek, LongestWeek.plusDays(6), today),
                    Modifier.alpha(0f).clearAndSetSemantics {},
                    textAlign = TextAlign.Center,
                    style = style,
                )
                Text(
                    range(monday, monday.plusDays(6), today),
                    textAlign = TextAlign.Center,
                    style = style,
                )
            }
            Text(
                stringResource(
                    if (isThisWeek) R.string.plan_this_week else R.string.plan_back_to_this_week
                ),
                color = if (isThisWeek) Palette.muted else Palette.accent,
                textAlign = TextAlign.Center,
                style = MaterialTheme.typography.labelLarge,
            )
        }
        RoundButton(
            R.drawable.ic_chevron_right,
            stringResource(R.string.plan_week_next),
            { turnTo(pager.currentPage + 1) },
            enabled = pager.currentPage < pager.pageCount - 1,
        )
    }
}
