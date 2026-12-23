package de.hugin.app.ui.today

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.food.FoodCard
import de.hugin.app.ui.habits.HabitsCard
import de.hugin.app.ui.long
import de.hugin.app.ui.settings.ExportReminderCard
import de.hugin.app.ui.settings.GarminHintCard
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.weight.WeightCard
import java.time.LocalDate
import java.time.LocalDateTime

@Composable
fun TodayScreen(
    core: Core,
    garmin: Garmin,
    now: LocalDateTime,
    bottomBar: @Composable () -> Unit,
    onOpenFood: () -> Unit,
    onOpenWeight: () -> Unit,
    onOpenHabit: (id: String, day: LocalDate) -> Unit,
    onOpenHabits: () -> Unit,
    onNewHabit: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenGarmin: () -> Unit,
    onOpenData: () -> Unit,
) {
    val today = now.toLocalDate()
    val food = core.query(today) { it.foodCard(today) }
    val weight = core.query(today) { it.weightCard(today) }
    val habits = core.query(today) { it.habitsCard(today) }
    val reminder = core.query(today) { it.exportReminder(today) }
    val garminState by garmin.state.collectAsStateWithLifecycle()
    val keyExpiresOn = garminState?.expiresOn
    val keyHint =
        core.query(keyExpiresOn, today) { hugin ->
            keyExpiresOn?.let { hugin.garminKeyHint(it, today) }
        }
    Scaffold(bottomBar = bottomBar) { padding ->
        // Composed with its cards only: an empty column would forget how far it was scrolled.
        if (food == null || weight == null || habits == null) return@Scaffold
        if (reminder == null || garminState == null || keyHint == null) return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            MainHeader(stringResource(greeting(now.hour)), today.long()) {
                RoundButton(
                    R.drawable.ic_settings,
                    stringResource(R.string.settings),
                    onOpenSettings,
                )
            }
            keyHint.value?.let { GarminHintCard(it, onOpen = onOpenGarmin) }
            reminder.value?.let {
                ExportReminderCard(
                    it,
                    onOpen = onOpenData,
                    onLater = { core.send { it.snoozeExportReminder(today) } },
                )
            }
            FoodCard(food.value, onOpenFood)
            WeightCard(weight.value, onOpenWeight)
            HabitsCard(
                habits.value,
                onTick = { habit, done ->
                    core.send { it.tickHabit(habit.id, habits.value.day, done, today) }
                },
                onOpen = { onOpenHabit(it.id, habits.value.day) },
                onOpenAll = onOpenHabits,
                onNew = onNewHabit,
            )
        }
    }
}

private fun greeting(hour: Int) =
    when (hour) {
        in 5..11 -> R.string.greeting_morning
        in 12..17 -> R.string.greeting_afternoon
        else -> R.string.greeting_evening
    }
