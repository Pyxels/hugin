package de.hugin.app.ui.habits

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.SegmentBar
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HabitRow
import de.hugin.bridge.HabitsCard

/** The habits due or done today, on Today, and one whose timer runs. */
@Composable
fun HabitsCard(
    card: HabitsCard,
    timer: TimerControls,
    onTick: (HabitRow, Boolean) -> Unit,
    onOpen: (HabitRow) -> Unit,
    onOpenAll: () -> Unit,
    onNew: () -> Unit,
) {
    if (card.habits.isEmpty()) {
        if (card.any) {
            HuginCard(onClick = onOpenAll) {
                Label()
                Muted(stringResource(R.string.habits_none_due))
            }
        } else {
            NoHabitsCard(onNew)
        }
        return
    }
    val inset = circleInset(IconSize.circleSmall)
    HuginCard(
        contentPadding =
            PaddingValues(
                start = Space.card - inset,
                top = Space.card,
                end = Space.card - Space.tight,
                bottom = Space.tight,
            )
    ) {
        Row(
            Modifier.fillMaxWidth().padding(start = inset, end = Space.tight),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Label()
            SegmentBar(card.done.toInt(), card.total.toInt(), Modifier.weight(1f))
            if (card.total > 0u) {
                Text(
                    stringResource(R.string.habits_done, card.done.toInt(), card.total.toInt()),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
        Column {
            card.habits.forEach { habit ->
                val running = timer.of(habit.id, card.day)
                Row(
                    Modifier.fillMaxWidth()
                        .clip(CircleShape)
                        .clickable { onOpen(habit) }
                        // Inside the round corners, in line with the card's label.
                        .padding(end = Space.tight),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    HabitCircle(
                        habit.name,
                        habit.done,
                        enabled = true,
                        onTick = { onTick(habit, it) },
                        size = IconSize.circleSmall,
                    )
                    Column(Modifier.weight(1f)) {
                        Text(habit.name, style = MaterialTheme.typography.bodyLarge)
                        if (running != null) {
                            TimerText(running)
                            ProgressBar(running.share, Modifier.padding(vertical = Space.tight))
                        }
                    }
                    if (running != null) {
                        TimerButtons(running, timer)
                        return@Row
                    }
                    if (habit.canStartTimer) {
                        StartTimerButton(habit.name) { timer.onStart(habit.id) }
                    }
                    HabitDots(habit.dots)
                    Text(
                        habit.progress.shortText(),
                        Modifier.padding(start = Space.tight).widthIn(min = ChartMark.streakWidth),
                        textAlign = TextAlign.End,
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
        }
    }
}

/** Offers to create the first habit. */
@Composable
fun NoHabitsCard(onNew: () -> Unit) {
    HuginCard(onClick = onNew) {
        Label()
        Muted(stringResource(R.string.habits_none))
        Text(
            stringResource(R.string.habit_new),
            color = Palette.accent,
            style = MaterialTheme.typography.bodyLarge,
        )
    }
}

@Composable
private fun Label() {
    Text(
        stringResource(R.string.habits),
        color = Palette.muted,
        style = MaterialTheme.typography.bodyMedium,
    )
}

@Composable
private fun Muted(text: String) {
    Text(text, color = Palette.muted, style = MaterialTheme.typography.bodyLarge)
}
