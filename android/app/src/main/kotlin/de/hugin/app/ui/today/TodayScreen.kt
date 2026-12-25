package de.hugin.app.ui.today

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.Garmin
import de.hugin.app.R
import de.hugin.app.Subject
import de.hugin.app.query
import de.hugin.app.ui.checkins.CheckInCard
import de.hugin.app.ui.checkins.CheckInOnDay
import de.hugin.app.ui.checkins.title
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.CardsBelow
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.habits.HabitsCard
import de.hugin.app.ui.habits.TimerControls
import de.hugin.app.ui.health.NumbersCard
import de.hugin.app.ui.health.SmallSleepCard
import de.hugin.app.ui.long
import de.hugin.app.ui.plan.TrainingCard
import de.hugin.app.ui.plan.planDay
import de.hugin.app.ui.plan.rememberPlanChanges
import de.hugin.app.ui.settings.ExportReminderCard
import de.hugin.app.ui.settings.GarminHintCard
import de.hugin.app.ui.targets.FollowTrainingCard
import de.hugin.app.ui.targets.ProposalCard
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.weight.WeightCard
import de.hugin.bridge.CheckInCard
import de.hugin.bridge.CheckInCardState
import de.hugin.bridge.CheckInStep
import de.hugin.bridge.dayAt
import java.time.LocalDate
import java.time.LocalDateTime

@Composable
fun TodayScreen(
    core: Core,
    logger: FoodLogger,
    garmin: Garmin,
    timer: TimerControls,
    now: LocalDateTime,
    bottomBar: @Composable () -> Unit,
    onOpenFood: () -> Unit,
    onOpenPlate: () -> Unit,
    onOpenTraining: (setsUp: Boolean) -> Unit,
    onOpenHealth: () -> Unit,
    onOpenFoodAndWeight: () -> Unit,
    onLogWeight: () -> Unit,
    onOpenHabit: (id: String, day: LocalDate) -> Unit,
    onOpenHabits: () -> Unit,
    onNewHabit: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenGarmin: () -> Unit,
    onOpenData: () -> Unit,
    onOpenCheckIn: (CheckInOnDay) -> Unit,
    onOpenPastCheckIns: () -> Unit,
    dismissed: CheckInOnDay?,
    onDismissed: (CheckInOnDay?) -> Unit,
) {
    val today = dayAt(now)
    // With what they are about: for another day a card is just there, nothing moves to it.
    val food =
        core.query(now) {
            val day = dayAt(now)
            Triple(day, it.foodNow(day, now), it.foodQuestions(day))
        }
    val plan = core.query(now) { dayAt(now).let { day -> day to it.planDay(day, now) } }
    val weight = core.query(today) { it.weightCard(today) }
    val health = core.query(today) { today to it.healthCards(today) }
    val habits = core.query(today) { it.habitsCard(today) }
    val reminder = core.query(today) { today to it.exportReminder(today) }
    val garminState by garmin.state.collectAsStateWithLifecycle()
    val keyExpiresOn = garminState?.expiresOn
    val hasKey = keyExpiresOn != null
    val checkIn = core.query(now, hasKey) { (dayAt(now) to hasKey) to it.checkInCard(now, hasKey) }
    val keyHint =
        core.query(keyExpiresOn, now) { hugin ->
            (today to keyExpiresOn) to keyExpiresOn?.let { hugin.garminKeyHint(it, now) }
        }
    val snackbar = remember { SnackbarHostState() }
    val changes = rememberPlanChanges(core, snackbar)
    val hasNewAnswer = core.query { it.hasNewCoachAnswer() }?.value == true
    dismissed?.let { DismissedMessage(core, it, snackbar, onEnded = { onDismissed(null) }) }
    Scaffold(bottomBar = bottomBar, snackbarHost = { SnackbarHost(snackbar) }) { padding ->
        // Composed with its cards only: an empty column would forget how far it was scrolled.
        if (food == null || plan == null || weight == null || habits == null) return@Scaffold
        if (health == null || reminder == null || !timer.isRead) return@Scaffold
        val access = garminState
        if (access == null || keyHint == null || checkIn == null) return@Scaffold
        val (foodDay, foodNow, questions) = food.value
        val (healthDay, healthCards) = health.value
        val (hintFor, hint) = keyHint.value
        val (reminderDay, reminderCard) = reminder.value
        val (planDay, training) = plan.value
        val (checkInFor, dueOrDone) = checkIn.value
        // The card of the training carries the signal.
        val checkInCard = dueOrDone.takeUnless {
            training != null && it?.state is CheckInCardState.Signal
        }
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
            CardsBelow(
                listOf(
                    checkInCard,
                    questions.proposal,
                    questions.trainingSuggestion.isEmpty(),
                    foodNow.plate == null,
                    foodNow.offer == null,
                )
            ) {
                Column {
                    key(hintFor) {
                        Appearing(hint, below = Space.gap) {
                            GarminHintCard(it, onOpen = onOpenGarmin)
                        }
                    }
                    key(planDay) {
                        TrainingCard(
                            training,
                            planDay,
                            changes,
                            hasNewAnswer,
                            onOpen = { onOpenTraining(false) },
                            onSetUp = { onOpenTraining(true) },
                        )
                    }
                    key(checkInFor) {
                        Appearing(
                            checkInCard,
                            above = Space.gap,
                            id = { "${it.day} ${it.part} ${it.state::class.java.name}" },
                        ) {
                            CheckInCard(
                                core,
                                garmin,
                                access,
                                it,
                                now,
                                onOpen = { onOpenCheckIn(CheckInOnDay(it.day, it.part)) },
                                onRate = { rating ->
                                    onOpenCheckIn(CheckInOnDay(it.day, it.part, rating = rating))
                                },
                                onHurt = {
                                    onOpenCheckIn(CheckInOnDay(it.day, it.part, CheckInStep.PAIN))
                                },
                                onOpenPast = onOpenPastCheckIns,
                                onDismiss = {
                                    core.send { hugin -> hugin.dismissCheckIn(it.day, it.part) }
                                    onDismissed(CheckInOnDay(it.day, it.part))
                                },
                            )
                        }
                    }
                    key(foodDay) {
                        Appearing(
                            questions.proposal?.let { it to questions.numbers },
                            above = Space.gap,
                            id = { it.first.day },
                        ) { (proposal, numbers) ->
                            ProposalCard(core.about(Subject.Target), proposal, numbers)
                        }
                        Appearing(
                            questions.trainingSuggestion.takeIf { it.isNotEmpty() },
                            above = Space.gap,
                        ) {
                            FollowTrainingCard(core.about(Subject.Target), it, foodDay)
                        }
                        Spacer(Modifier.height(Space.gap))
                        FoodCard(
                            foodNow,
                            logger,
                            foodDay,
                            onOpenFood,
                            onOpenPlate,
                            onSetGoal = onOpenFoodAndWeight,
                        )
                    }
                }
                key(healthDay) {
                    if (hasKey || healthCards.hasData) {
                        Row(
                            Modifier.height(IntrinsicSize.Min),
                            horizontalArrangement = Arrangement.spacedBy(Space.gap),
                        ) {
                            val half = Modifier.weight(1f).fillMaxHeight()
                            SmallSleepCard(healthCards, today, onOpenHealth, half)
                            WeightCard(weight.value, onOpenFoodAndWeight, onLogWeight, half)
                        }
                        NumbersCard(healthCards.numbers, today, onOpenHealth)
                    } else {
                        WeightCard(weight.value, onOpenFoodAndWeight, onLogWeight)
                    }
                }
                Column {
                    key(habits.value.day) {
                        HabitsCard(
                            habits.value,
                            timer,
                            onTick = { habit, done ->
                                timer.tick(habit.id, habits.value.day, done)
                            },
                            onOpen = { onOpenHabit(it, habits.value.day) },
                            onOpenAll = onOpenHabits,
                            onNew = onNewHabit,
                        )
                    }
                    key(reminderDay) {
                        Appearing(reminderCard, above = Space.gap) {
                            ExportReminderCard(
                                it,
                                onOpen = onOpenData,
                                onLater = {
                                    core.about(Subject.Data).send { it.snoozeExportReminder(today) }
                                },
                            )
                        }
                    }
                }
            }
        }
    }
}

/** Says that the card of a check-in is gone, with Undo. */
@Composable
private fun DismissedMessage(
    core: Core,
    checkIn: CheckInOnDay,
    snackbar: SnackbarHostState,
    onEnded: () -> Unit,
) {
    val text = stringResource(R.string.check_in_dismissed, stringResource(checkIn.part.title))
    val undo = stringResource(R.string.undo)
    LaunchedEffect(checkIn) {
        val result = snackbar.showSnackbar(text, undo, duration = SnackbarDuration.Long)
        if (result == SnackbarResult.ActionPerformed) {
            core.send { it.bringBackCheckIn(checkIn.day, checkIn.part) }
        }
        onEnded()
    }
}

private fun greeting(hour: Int) =
    when (hour) {
        in 4..11 -> R.string.greeting_morning
        in 12..17 -> R.string.greeting_afternoon
        else -> R.string.greeting_evening
    }
