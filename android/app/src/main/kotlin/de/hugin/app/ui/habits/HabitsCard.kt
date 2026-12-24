package de.hugin.app.ui.habits

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.SegmentBar
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HabitRow
import de.hugin.bridge.HabitsCard

/** The habits due or done today, on Today, and one whose timer runs; below them those to avoid. */
@Composable
fun HabitsCard(
    card: HabitsCard,
    timer: TimerControls,
    onTick: (HabitRow, Boolean) -> Unit,
    onOpen: (id: String) -> Unit,
    onOpenAll: () -> Unit,
    onNew: () -> Unit,
) {
    if (card.habits.isEmpty() && card.avoid.isEmpty()) {
        if (card.any) {
            HuginCard(onClick = onOpenAll) {
                Label(stringResource(R.string.habits))
                NoneText(stringResource(R.string.habits_none_due))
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
            Label(stringResource(R.string.habits))
            if (card.total > 0u) {
                SegmentBar(card.done.toInt(), card.total.toInt(), Modifier.weight(1f))
                Text(
                    stringResource(R.string.habits_done, card.done.toInt(), card.total.toInt()),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
        if (card.noneDue) {
            Box(Modifier.padding(start = inset, end = Space.tight)) {
                NoneText(stringResource(R.string.habits_none_due))
            }
        }
        MovingRows(card.habits, { it.id }) { habit ->
            val running = timer.of(habit.id, card.day)
            Row(
                Modifier.fillMaxWidth()
                    .clip(MaterialTheme.shapes.small)
                    .clickable { onOpen(habit.id) }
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
                StartAndEnd(
                    Modifier.weight(1f),
                    end = {
                        if (running != null) {
                            TimerButtons(running, timer)
                            return@StartAndEnd
                        }
                        GoOnButton(habit, card.day, timer)
                        HabitDots(habit.dots)
                        Text(
                            habit.progress.shortText(),
                            // Clear of the round corner also below the name.
                            Modifier.padding(vertical = Space.tight)
                                .padding(start = Space.tight)
                                .widthIn(min = ChartMark.streakWidth),
                            textAlign = TextAlign.End,
                            style = MaterialTheme.typography.labelLarge,
                        )
                    },
                ) {
                    Text(habit.name, style = MaterialTheme.typography.bodyLarge)
                    Appearing(running) {
                        TimerText(it)
                        ProgressBar(it.share, Modifier.padding(vertical = Space.tight))
                    }
                }
            }
        }
        if (card.avoid.isNotEmpty()) {
            Box(Modifier.padding(start = inset, top = Space.tight, end = Space.tight)) {
                Label(stringResource(R.string.habits_avoid))
            }
        }
        MovingRows(card.avoid, { it.id }) { habit ->
            AvoidRow(
                habit,
                card.day,
                canMark = true,
                timer,
                MaterialTheme.typography.bodyLarge,
                IconSize.circleSmall,
                // As the habits above.
                spacing = 0.dp,
                Modifier.fillMaxWidth()
                    .clip(MaterialTheme.shapes.small)
                    .clickable { onOpen(habit.id) }
                    .padding(end = Space.tight, top = Space.tight, bottom = Space.tight),
            )
        }
    }
}

/** Offers to create the first habit. */
@Composable
fun NoHabitsCard(onNew: () -> Unit) {
    HuginCard(onClick = onNew) {
        Label(stringResource(R.string.habits))
        NoneText(stringResource(R.string.habits_none))
        Text(
            stringResource(R.string.habit_new),
            color = Palette.accent,
            style = MaterialTheme.typography.bodyLarge,
        )
    }
}
