package de.hugin.app.ui.today

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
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
import de.hugin.app.ui.checkins.CheckInCard
import de.hugin.app.ui.checkins.CheckInOnDay
import de.hugin.app.ui.components.CardsBelow
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.food.FoodCard
import de.hugin.app.ui.habits.HabitsCard
import de.hugin.app.ui.habits.TimerControls
import de.hugin.app.ui.health.NumbersCard
import de.hugin.app.ui.health.SmallSleepCard
import de.hugin.app.ui.long
import de.hugin.app.ui.settings.ExportReminderCard
import de.hugin.app.ui.settings.GarminHintCard
import de.hugin.app.ui.settings.garminKeyHint
import de.hugin.app.ui.targets.ProposalCard
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.weight.WeightCard
import java.time.LocalDate
import java.time.LocalDateTime

@Composable
fun TodayScreen(
    core: Core,
    garmin: Garmin,
    timer: TimerControls,
    now: LocalDateTime,
    bottomBar: @Composable () -> Unit,
    onOpenFood: () -> Unit,
    onOpenHealth: () -> Unit,
    onOpenTargets: () -> Unit,
    onOpenWeight: () -> Unit,
    onOpenHabit: (id: String, day: LocalDate) -> Unit,
    onOpenHabits: () -> Unit,
    onNewHabit: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenGarmin: () -> Unit,
    onOpenData: () -> Unit,
    onOpenCheckIn: (CheckInOnDay) -> Unit,
    onOpenPastCheckIns: () -> Unit,
) {
    val today = now.toLocalDate()
    val food = core.query(today) { it.foodCard(today) }
    val weight = core.query(today) { it.weightCard(today) }
    val health = core.query(today) { it.healthCards(today) }
    val habits = core.query(today) { it.habitsCard(today) }
    val reminder = core.query(today) { it.exportReminder(today) }
    val garminState by garmin.state.collectAsStateWithLifecycle()
    val keyExpiresOn = garminState?.expiresOn
    val hasKey = keyExpiresOn != null
    val checkIn = core.query(now, hasKey) { it.checkInCard(now, hasKey) }
    val keyHint = core.garminKeyHint(keyExpiresOn, today)
    Scaffold(bottomBar = bottomBar) { padding ->
        // Composed with its cards only: an empty column would forget how far it was scrolled.
        if (food == null || weight == null || habits == null) return@Scaffold
        if (health == null || reminder == null) return@Scaffold
        val access = garminState
        if (access == null || keyHint == null || checkIn == null) return@Scaffold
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
            CardsBelow(listOf(checkIn.value, food.value.proposal)) {
                checkIn.value?.let {
                    CheckInCard(
                        core,
                        garmin,
                        access,
                        it,
                        today,
                        onOpen = { onOpenCheckIn(CheckInOnDay(it.day, it.part)) },
                        onOpenPast = onOpenPastCheckIns,
                    )
                }
                food.value.proposal?.let { ProposalCard(core, it) }
                FoodCard(food.value, onOpenFood, onSetGoal = onOpenTargets)
                if (keyExpiresOn != null || health.value.hasData) {
                    Row(
                        Modifier.height(IntrinsicSize.Min),
                        horizontalArrangement = Arrangement.spacedBy(Space.gap),
                    ) {
                        val half = Modifier.weight(1f).fillMaxHeight()
                        SmallSleepCard(health.value, today, onOpenHealth, half)
                        WeightCard(weight.value, onOpenWeight, half)
                    }
                    NumbersCard(health.value.numbers, today, onOpenHealth)
                } else {
                    WeightCard(weight.value, onOpenWeight)
                }
                HabitsCard(
                    habits.value,
                    timer,
                    onTick = { habit, done ->
                        timer.tick(habit.id, habits.value.day, done)
                    },
                    onOpen = { onOpenHabit(it.id, habits.value.day) },
                    onOpenAll = onOpenHabits,
                    onNew = onNewHabit,
                )
            }
        }
    }
}

private fun greeting(hour: Int) =
    when (hour) {
        in 5..11 -> R.string.greeting_morning
        in 12..17 -> R.string.greeting_afternoon
        else -> R.string.greeting_evening
    }
