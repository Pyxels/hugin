package de.hugin.app.ui.habits

import androidx.compose.foundation.layout.Arrangement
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
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.ArchivedHabit
import de.hugin.bridge.HabitRow
import de.hugin.bridge.HabitsDay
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
        val habits = loaded?.value ?: return@Scaffold
        LazyColumn(
            Modifier.fillMaxSize().padding(padding),
            contentPadding = PaddingValues(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            item {
                MainHeader(stringResource(R.string.habits)) {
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
            item {
                WeekStrip(
                    core,
                    pager,
                    selected,
                    today,
                    onPick = { picked = it.takeIf { day -> day != today } },
                )
            }
            if (selected != today) {
                item {
                    DayTitle(selected) {
                        picked = null
                        scope.launch { pager.animateScrollToPage(currentWeek) }
                    }
                }
            }
            habitRows(
                habits,
                timer,
                onTick = { row, done -> timer.tick(row.id, habits.day, done) },
                onOpen = { onOpen(it.id, habits.day) },
                onNew = onNew,
            )
            if (habits.archived.isNotEmpty()) {
                item { SectionTitle(stringResource(R.string.habits_archived)) }
                items(habits.archived, key = { "archived ${it.id}" }) { habit ->
                    ArchivedCard(
                        habit,
                        onOpen = { onEdit(habit.id) },
                        onRestore = { core.send { it.restoreHabit(habit.id, today) } },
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
    onNew: () -> Unit,
) {
    if (habits.due.isEmpty()) {
        item {
            when {
                habits.notDue.isEmpty() && habits.archived.isEmpty() -> NoHabitsCard(onNew)
                else -> NoneDue()
            }
        }
    }
    val row =
        @Composable { habit: HabitRow ->
            HabitCard(habit, habits, timer, { onTick(habit, it) }, { onOpen(habit) })
        }
    items(habits.due, key = { it.id }) { row(it) }
    if (habits.notDue.isNotEmpty()) {
        item { SectionTitle(stringResource(R.string.habits_not_due)) }
        items(habits.notDue, key = { it.id }) { row(it) }
    }
}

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
private fun DayTitle(day: LocalDate, onToday: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(start = Space.tight),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(day.long(), style = MaterialTheme.typography.titleMedium)
        TextButton(onToday) { Text(stringResource(R.string.habits_back_to_today)) }
    }
}

@Composable
private fun SectionTitle(text: String) {
    Text(
        text,
        Modifier.padding(start = Space.tight, top = Space.tight),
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
) {
    val running = timer.of(habit.id, day.day)
    HuginCard(
        onClick = onOpen,
        contentPadding =
            PaddingValues(
                start = Space.card - circleInset(IconSize.circle),
                top = Space.gap,
                end = Space.card,
                bottom = Space.gap,
            ),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            HabitCircle(habit.name, habit.done, day.canTick, onTick)
            Column(Modifier.weight(1f)) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(Space.tight),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(habit.name, style = MaterialTheme.typography.titleMedium)
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(Space.tight),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            SmallIcon(habit.icon.drawable)
                            if (running != null) TimerText(running) else StateText(habit)
                        }
                    }
                    if (running != null) {
                        TimerButtons(running, timer)
                    } else {
                        if (habit.canStartTimer) {
                            StartTimerButton(habit.name) { timer.onStart(habit.id) }
                        }
                        Column(horizontalAlignment = Alignment.End) {
                            HabitDots(habit.dots)
                            Text(
                                habit.progress.text(),
                                Modifier.padding(top = Space.tight),
                                style = MaterialTheme.typography.labelLarge,
                            )
                        }
                    }
                }
                (running?.share ?: habit.share)?.let {
                    ProgressBar(it, Modifier.padding(top = Space.tight))
                }
            }
        }
    }
}

/** The amount, or the schedule where that says more. */
@Composable
private fun StateText(habit: HabitRow) {
    Text(
        habit.amount?.let { it.kind.amountText(it.amount) } ?: habit.schedule.text(),
        color = Palette.muted,
        style = MaterialTheme.typography.bodySmall,
    )
}

@Composable
private fun ArchivedCard(habit: ArchivedHabit, onOpen: () -> Unit, onRestore: () -> Unit) {
    HuginCard(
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
private fun SmallIcon(drawable: Int) {
    Icon(
        painterResource(drawable),
        contentDescription = null,
        Modifier.size(IconSize.small),
        tint = Palette.muted,
    )
}
