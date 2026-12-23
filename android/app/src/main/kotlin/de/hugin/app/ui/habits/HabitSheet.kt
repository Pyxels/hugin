package de.hugin.app.ui.habits

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.layout.layout
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.offset
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.rememberHuginSheetState
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HabitKind
import de.hugin.bridge.HabitNumber
import de.hugin.bridge.HabitSheet
import de.hugin.bridge.HabitStreak
import de.hugin.bridge.maxHabitNumber
import java.time.LocalDate
import kotlinx.coroutines.launch

/**
 * One habit on [day] with what was done of it, and dragged up its streaks and a calendar to pick
 * another day from. Every change is written at once.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HabitSheet(
    core: Core,
    timer: TimerControls,
    id: String,
    day: LocalDate,
    today: LocalDate,
    onPickDay: (LocalDate) -> Unit,
    onEdit: () -> Unit,
    onClose: () -> Unit,
) {
    val habit = core.query(id, day, today) { it.habitSheet(id, day, today) }?.value ?: return
    val streaks = core.query(id, today) { it.habitStreaks(id, today) }?.value ?: return
    val running = timer.of(id, habit.day)
    // What is being typed stays until the circle, a skip or the end of the timer replaces it.
    var typed by remember(habit.day, running?.id) { mutableStateOf<String?>(null) }
    val sheet = rememberHuginSheetState(opensHalf = true)
    val scope = rememberCoroutineScope()
    HuginSheet(onClose, sheet) {
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                habit.name,
                Modifier.weight(1f).semantics { heading() },
                style = MaterialTheme.typography.titleLarge,
            )
            RoundButton(
                R.drawable.ic_pencil,
                stringResource(R.string.habit_edit),
                onEdit,
                color = Palette.track,
            )
        }
        DayRow(
            habit,
            onTick = { done ->
                timer.tick(id, habit.day, done) { typed = null }
            },
            onSkip = { skipped ->
                timer.skip(id, habit.day, skipped) { typed = null }
            },
        )
        habit.kind.amountText(habit.amount)?.let { amount ->
            val number =
                if (habit.kind is HabitKind.Timed) HabitNumber.MINUTES_AMOUNT
                else HabitNumber.COUNT_AMOUNT
            NumberField(
                number,
                typed ?: habit.amount.takeIf { it > 0u }?.toString().orEmpty(),
                suffix = null,
                onChange = { text ->
                    typed = text
                    core.send { it.setHabitAmount(id, habit.day, text.number(), today) }
                },
                // The keyboard would cover the half open sheet.
                Modifier.onFocusChanged { if (it.hasFocus) scope.launch { sheet.expand() } },
                enabled = habit.canTick,
                max = maxHabitNumber(number),
            )
            if (running == null) {
                ProgressBar(habit.share)
                Text(amount, color = Palette.muted, style = MaterialTheme.typography.bodyMedium)
            }
        }
        if (running != null) {
            TimerPanel(running, timer, habit.day)
        } else if (habit.canStartTimer) {
            Button({ timer.onStart(id) }, Modifier.fillMaxWidth().heightIn(Space.touchTarget)) {
                IconAndText(R.drawable.ic_play, stringResource(R.string.timer_start))
            }
        }
        if (!habit.canTick) {
            Text(
                stringResource(R.string.future_day),
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            StreakNumber(R.drawable.ic_flame, R.string.habit_streak, streaks.current)
            StreakNumber(R.drawable.ic_trophy, R.string.habit_streak_best, streaks.best)
        }
        HabitCalendar(core, id, habit.day, today, onPickDay)
    }
}

@Composable
private fun RowScope.StreakNumber(
    @DrawableRes icon: Int,
    @StringRes label: Int,
    streak: HabitStreak,
) {
    Column(Modifier.weight(1f)) {
        CardLabel(icon, stringResource(label))
        Text(streak.text(), style = MaterialTheme.typography.headlineSmall)
    }
}

@Composable
private fun DayRow(
    habit: HabitSheet,
    onTick: (Boolean) -> Unit,
    onSkip: (Boolean) -> Unit,
) {
    Row(
        // The circle lines up with the title, not its touch target.
        Modifier.fillMaxWidth().layout { row, constraints ->
            val inset = circleInset(IconSize.circle).roundToPx()
            val placed = row.measure(constraints.offset(horizontal = inset))
            layout(placed.width - inset, placed.height) { placed.place(-inset, 0) }
        },
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        HabitCircle(habit.name, habit.done, habit.canTick, onTick)
        Column(Modifier.weight(1f)) {
            Text(habit.day.long(), style = MaterialTheme.typography.titleMedium)
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    painterResource(habit.icon.drawable),
                    contentDescription = null,
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
                Text(
                    if (habit.skipped) stringResource(R.string.habit_state_skipped)
                    else habit.schedule.text(),
                    color = Palette.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
        if (habit.canTick) SkipButton(habit.skipped) { onSkip(!habit.skipped) }
    }
}

@Composable
private fun SkipButton(skipped: Boolean, onClick: () -> Unit) {
    OutlinedButton(
        onClick,
        Modifier.heightIn(min = Space.touchTarget),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = Palette.text),
        border = BorderStroke(Space.border, Palette.outline),
        contentPadding = PaddingValues(horizontal = Space.card),
    ) {
        if (skipped) {
            Text(stringResource(R.string.habit_unskip))
        } else {
            IconAndText(R.drawable.ic_skip, stringResource(R.string.habit_skip))
        }
    }
}
