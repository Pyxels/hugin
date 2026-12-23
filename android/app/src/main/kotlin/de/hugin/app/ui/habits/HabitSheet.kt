package de.hugin.app.ui.habits

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HabitKind
import de.hugin.bridge.HabitNumber
import de.hugin.bridge.HabitSheet
import de.hugin.bridge.maxHabitNumber
import java.time.LocalDate

/** One habit on [day], with what was done of it. Every change is written at once. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HabitSheet(
    core: Core,
    id: String,
    day: LocalDate,
    today: LocalDate,
    onEdit: () -> Unit,
    onClose: () -> Unit,
) {
    val habit = core.query(id, day, today) { it.habitSheet(id, day, today) }?.value ?: return
    // What is being typed stays until the circle replaces it.
    var typed by remember { mutableStateOf<String?>(null) }
    HuginSheet(onClose) {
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
            day,
            onTick = { done ->
                typed = null
                core.send { it.tickHabit(id, day, done, today) }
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
                    core.send { it.setHabitAmount(id, day, text.number(), today) }
                },
                enabled = habit.canTick,
                max = maxHabitNumber(number),
            )
            ProgressBar(habit.share)
            Text(amount, color = Palette.muted, style = MaterialTheme.typography.bodyMedium)
        }
        if (!habit.canTick) {
            Text(
                stringResource(R.string.future_day),
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}

@Composable
private fun DayRow(habit: HabitSheet, day: LocalDate, onTick: (Boolean) -> Unit) {
    Row(
        // The circle lines up with the title, not its touch target.
        Modifier.offset(x = -circleInset(IconSize.circle)),
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        HabitCircle(habit.name, habit.done, habit.canTick, onTick)
        Column(Modifier.weight(1f)) {
            Text(day.long(), style = MaterialTheme.typography.titleMedium)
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
                    habit.schedule.text(),
                    color = Palette.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}
