package de.hugin.app.ui.habits

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.components.rememberMovingListState
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.HabitRow
import de.hugin.bridge.HabitToAvoid
import de.hugin.bridge.HabitsDay
import de.hugin.bridge.ListedHabit
import java.time.LocalDate
import kotlinx.coroutines.launch

/** The habits of a day and the weeks to pick it from. An archived habit opens its form. */
@Composable
fun HabitsScreen(
    core: Core,
    timer: TimerControls,
    today: LocalDate,
    bottomBar: @Composable () -> Unit,
    onOpen: (id: String, day: LocalDate) -> Unit,
    onEdit: (id: String) -> Unit,
    onNew: () -> Unit,
    onOrder: () -> Unit,
) {
    var picked by rememberSaveable { mutableStateOf<LocalDate?>(null) }
    val selected = picked ?: today
    val currentWeek = weekPage(today)
    val pager = rememberPagerState(currentWeek) { currentWeek + 1 }
    var shownWeek by rememberSaveable { mutableIntStateOf(currentWeek) }
    LaunchedEffect(currentWeek) {
        if (shownWeek != currentWeek && picked == null) pager.scrollToPage(currentWeek)
        shownWeek = currentWeek
    }
    val scope = rememberCoroutineScope()

    val loaded = core.query(selected, today) { it.habitsDay(selected, today) }
    Scaffold(bottomBar = bottomBar) { padding ->
        // Composed with its rows only: an empty list would forget how far it was scrolled.
        val habits = loaded?.value?.takeIf { timer.isRead } ?: return@Scaffold
        LazyColumn(
            Modifier.fillMaxSize().padding(padding),
            // Another day is just there: nothing moves from one to the other.
            rememberMovingListState(habits.day),
            contentPadding = PaddingValues(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            item("header") {
                MainHeader(stringResource(R.string.habits)) {
                    if (habits.canOrder) {
                        TextButton(
                            onOrder,
                            Modifier.heightIn(min = Space.touchTarget),
                            // Narrow, for both buttons to fit beside the title on 360 dp.
                            contentPadding = PaddingValues(horizontal = Space.gap),
                        ) {
                            Text(
                                stringResource(R.string.habits_order),
                                style = MaterialTheme.typography.labelLarge,
                            )
                        }
                    }
                    Button(
                        onNew,
                        Modifier.heightIn(min = Space.touchTarget),
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(Palette.surface, Palette.text),
                    ) {
                        Text(
                            stringResource(R.string.habit_new),
                            style = MaterialTheme.typography.labelLarge,
                        )
                    }
                }
            }
            item("week") {
                WeekStrip(
                    core,
                    pager,
                    selected,
                    today,
                    onPick = { picked = it.takeIf { day -> day != today } },
                )
            }
            // The strip can show another week than that of the list.
            if (habits.day != today || pager.currentPage != weekPage(today)) {
                item("day") {
                    Column(Modifier.movingRow(this)) {
                        DayTitle(habits.day, today) {
                            picked = null
                            scope.launch {
                                pager.animateScrollToPage(
                                    currentWeek,
                                    animationSpec = Motion.change(),
                                )
                            }
                        }
                        if (!habits.canTick) {
                            Caption(
                                stringResource(R.string.habits_future),
                                Modifier.padding(horizontal = Space.tight),
                            )
                        }
                    }
                }
            }
            habitRows(
                habits,
                timer,
                onTick = { row, done -> timer.tick(row.id, habits.day, done) },
                onOpen = { onOpen(it.id, habits.day) },
                onOpenAvoided = { onOpen(it.id, habits.day) },
                onNew = onNew,
            )
            if (habits.archived.isNotEmpty()) {
                item("archived") {
                    SectionTitle(stringResource(R.string.habits_archived), Modifier.movingRow(this))
                }
                items(habits.archived, key = { "archived ${it.id}" }) { habit ->
                    ArchivedCard(
                        habit,
                        onOpen = { onEdit(habit.id) },
                        onRestore = { core.send { it.restoreHabit(habit.id, today) } },
                        Modifier.movingRow(this),
                    )
                }
            }
        }
    }
}

private fun LazyListScope.habitRows(
    habits: HabitsDay,
    timer: TimerControls,
    onTick: (HabitRow, Boolean) -> Unit,
    onOpen: (HabitRow) -> Unit,
    onOpenAvoided: (HabitToAvoid) -> Unit,
    onNew: () -> Unit,
) {
    if (habits.noneDue || !habits.any) {
        item("none") {
            Box(Modifier.movingRow(this)) {
                if (habits.any) NoneDue() else NoHabitsCard(onNew)
            }
        }
    }
    val row =
        @Composable { habit: HabitRow, modifier: Modifier ->
            key(habits.day) {
                HabitCard(
                    habit,
                    habits,
                    timer,
                    { onTick(habit, it) },
                    { onOpen(habit) },
                    modifier,
                )
            }
        }
    items(habits.due, key = { it.id }) { row(it, Modifier.movingRow(this)) }
    if (habits.notDue.isNotEmpty()) {
        item("not due") {
            SectionTitle(stringResource(R.string.habits_not_due), Modifier.movingRow(this))
        }
        items(habits.notDue, key = { it.id }) { row(it, Modifier.movingRow(this)) }
    }
    if (habits.avoid.isNotEmpty()) {
        item("avoid") {
            SectionTitle(stringResource(R.string.habits_avoid), Modifier.movingRow(this))
        }
        items(habits.avoid, key = { it.id }) {
            HuginCard(
                Modifier.movingRow(this),
                onClick = { onOpenAvoided(it) },
                contentPadding = RowPadding,
            ) {
                AvoidRow(
                    it,
                    habits.day,
                    habits.canTick,
                    timer,
                    MaterialTheme.typography.titleMedium,
                    IconSize.circle,
                    spacing = Space.tight,
                )
            }
        }
    }
}

private val RowPadding =
    PaddingValues(
        start = Space.card - circleInset(IconSize.circle),
        top = Space.gap,
        end = Space.card,
        bottom = Space.gap,
    )

@Composable
private fun NoneDue() {
    HuginCard {
        Text(
            stringResource(R.string.habits_none_due_on),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyLarge,
        )
    }
}

@Composable
private fun DayTitle(day: LocalDate, today: LocalDate, onToday: () -> Unit) {
    StartAndEnd(
        Modifier.fillMaxWidth().padding(start = Space.tight),
        end = {
            TextButton(onToday) { Text(stringResource(R.string.habits_back_to_today)) }
        },
    ) {
        Text(
            if (day.year == today.year) day.long() else day.withWeekday(),
            style = MaterialTheme.typography.titleMedium,
        )
    }
}

@Composable
private fun SectionTitle(text: String, modifier: Modifier) {
    Text(
        text,
        modifier.padding(start = Space.tight, top = Space.tight),
        color = Palette.muted,
        style = MaterialTheme.typography.bodyMedium,
    )
}

@Composable
private fun HabitCard(
    habit: HabitRow,
    day: HabitsDay,
    timer: TimerControls,
    onTick: (Boolean) -> Unit,
    onOpen: () -> Unit,
    modifier: Modifier,
) {
    val running = timer.of(habit.id, day.day)
    HuginCard(
        modifier,
        onClick = onOpen,
        contentPadding = RowPadding,
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            HabitCircle(habit.name, habit.done, day.canTick, onTick)
            Column(Modifier.weight(1f)) {
                StartAndEnd(
                    end = {
                        if (running != null) {
                            TimerButtons(running, timer)
                            return@StartAndEnd
                        }
                        GoOnButton(habit, day.day, timer)
                        Column(
                            Modifier.padding(start = Space.tight),
                            horizontalAlignment = Alignment.End,
                        ) {
                            HabitDots(habit.dots)
                            Text(
                                habit.progress.text(),
                                Modifier.padding(top = Space.tight),
                                style = MaterialTheme.typography.labelLarge,
                            )
                        }
                    }
                ) {
                    Text(habit.name, style = MaterialTheme.typography.titleMedium)
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(Space.tight),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        SmallIcon(habit.icon.drawable)
                        if (running != null) TimerText(running) else StateText(habit)
                    }
                }
                (running?.share ?: habit.share)?.let {
                    ProgressBar(it, Modifier.padding(top = Space.tight))
                }
            }
        }
    }
}

@Composable
private fun StateText(habit: HabitRow) {
    Text(
        habit.stateText(),
        color = Palette.muted,
        style = MaterialTheme.typography.bodySmall,
    )
}

@Composable
private fun ArchivedCard(
    habit: ListedHabit,
    onOpen: () -> Unit,
    onRestore: () -> Unit,
    modifier: Modifier,
) {
    HuginCard(
        modifier,
        onClick = onOpen,
        contentPadding = PaddingValues(start = Space.card, end = Space.tight),
    ) {
        Row(
            Modifier.heightIn(min = Space.touchTarget),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SmallIcon(habit.icon.drawable)
            Text(
                habit.name,
                Modifier.weight(1f),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyLarge,
            )
            TextButton(onRestore) { Text(stringResource(R.string.habit_restore)) }
        }
    }
}

@Composable
internal fun SmallIcon(drawable: Int) {
    Icon(
        painterResource(drawable),
        contentDescription = null,
        Modifier.size(IconSize.small),
        tint = Palette.muted,
    )
}
