package de.hugin.app.ui.habits

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import de.hugin.app.Core
import de.hugin.app.HabitTimer
import de.hugin.app.Loaded
import de.hugin.app.R
import de.hugin.app.timerText
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.duration
import de.hugin.app.ui.long
import de.hugin.app.ui.rememberPermissionRequest
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.AvoidState
import de.hugin.bridge.BridgeException
import de.hugin.bridge.HabitGoal
import de.hugin.bridge.HabitRow
import de.hugin.bridge.RunningTimer
import java.time.LocalDate
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.onSubscription

private const val SECOND = 1000L

/** The digits keep their place while they count. */
private const val EQUAL_DIGITS = "tnum"

/** The timer as the screens show and use it, with the changes by hand that end it. */
class TimerControls(
    private val core: Core,
    private val running: State<Loaded<RunningTimer?>?>,
    private val today: LocalDate,
    val canSignal: Boolean,
    val onStart: (habitId: String) -> Unit,
) {
    /** What ends the timer without logging, while the user is asked whether to. */
    var toConfirm by mutableStateOf<(() -> Unit)?>(null)

    /** Whether it is known if a timer runs. */
    val isRead: Boolean
        get() = running.value != null

    /** The timer of a habit, on the day that gets its time and also today after midnight. */
    fun of(habitId: String, day: LocalDate): RunningTimer? =
        running.value?.value?.takeIf { it.habitId == habitId && (day == today || day == it.day) }

    fun pause(timer: RunningTimer) = core.send { it.pauseTimer(timer.id) }

    fun resume(timer: RunningTimer) = core.send { it.resumeTimer(timer.id) }

    fun stop(timer: RunningTimer) = core.send { it.stopTimer(timer.id) }

    fun discard(timer: RunningTimer) {
        toConfirm = { core.send { it.discardTimer(timer.id) } }
    }

    /** Completes or clears a day; [onChange] is called when that happens. */
    fun tick(habitId: String, day: LocalDate, done: Boolean, onChange: () -> Unit = {}) {
        val change = {
            onChange()
            core.send { it.tickHabit(habitId, day, done, today) }
        }
        // A completed day has at least the time of its timer.
        if (done) change() else change(habitId, day, change)
    }

    fun addOne(habitId: String, day: LocalDate) = core.send {
        it.addOneToHabit(habitId, day, today)
    }

    fun takeOne(habitId: String, day: LocalDate) = core.send {
        it.takeOneFromHabit(habitId, day, today)
    }

    /** Marks once more that a habit to avoid happened, or takes the only mark back. */
    fun mark(
        habitId: String,
        day: LocalDate,
        state: AvoidState,
        onChange: () -> Unit = {},
    ) {
        onChange()
        if (state.goal is HabitGoal.AtMost) addOne(habitId, day)
        else tick(habitId, day, done = state.times == 0u)
    }

    fun skip(habitId: String, day: LocalDate, skipped: Boolean, onChange: () -> Unit) =
        change(habitId, day) {
            onChange()
            core.send { it.skipHabit(habitId, day, skipped, today) }
        }

    /** Asks first when [change] would lose the time of a timer. */
    private fun change(habitId: String, day: LocalDate, change: () -> Unit) {
        val timer = running.value?.value
        if (timer?.habitId == habitId && timer.day == day) toConfirm = change else change()
    }
}

@Composable
fun rememberTimerControls(core: Core, timer: HabitTimer, today: LocalDate): TimerControls {
    val running = core.runningTimer(onReached = timer::onShown)
    var canSignal by remember { mutableStateOf(timer.canSignal()) }
    LifecycleResumeEffect(timer) {
        canSignal = timer.canSignal()
        onPauseOrDispose {}
    }
    val askPermission = rememberPermissionRequest(onResult = timer::onPermission)
    return remember(core, running, today, canSignal, askPermission) {
        TimerControls(core, running, today, canSignal) { habitId ->
            core.send { it.startTimer(habitId, today) }
            askPermission()
        }
    }
}

/**
 * Read again with every full second of a timer that counts, while the app is visible. [onReached]
 * is called at the target, for Android 12 can delay the alarm.
 */
@Composable
private fun Core.runningTimer(onReached: () -> Unit): State<Loaded<RunningTimer?>?> {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    return produceState<Loaded<RunningTimer?>?>(null, this, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            changes
                .onSubscription { emit(Unit) }
                .collectLatest {
                    try {
                        do {
                            val timer = read { it.runningTimer() }
                            value = Loaded(timer)
                            if (timer?.done == true && timer.reachesAt != null) onReached()
                            delay(SECOND - (timer?.total ?: 0) % SECOND)
                        } while (timer?.countsFrom != null)
                    } catch (e: BridgeException) {
                        fail(e)
                    }
                }
        }
    }
}

/** In the row of a [habit]: starts its timer, or adds one to what is counted by hand. */
@Composable
fun GoOnButton(habit: HabitRow, day: LocalDate, controls: TimerControls) {
    if (habit.canStartTimer) {
        RowButton(R.drawable.ic_play, stringResource(R.string.timer_start_habit, habit.name)) {
            controls.onStart(habit.id)
        }
    }
    if (habit.canAddOne) {
        RowButton(R.drawable.ic_plus, stringResource(R.string.habit_add_one, habit.name)) {
            controls.addOne(habit.id, day)
        }
    }
}

/** Pause and stop, in the row of a habit. */
@Composable
fun RowScope.TimerButtons(timer: RunningTimer, controls: TimerControls) {
    if (timer.countsFrom == null) {
        RowButton(R.drawable.ic_play, stringResource(R.string.timer_resume)) {
            controls.resume(timer)
        }
    } else {
        RowButton(R.drawable.ic_pause, stringResource(R.string.timer_pause)) {
            controls.pause(timer)
        }
    }
    RowButton(R.drawable.ic_stop, stringResource(R.string.timer_stop)) { controls.stop(timer) }
}

@Composable
private fun RowButton(@DrawableRes icon: Int, description: String, onClick: () -> Unit) {
    IconButton(onClick, Modifier.size(Space.touchTarget)) {
        Icon(
            painterResource(icon),
            description,
            Modifier.size(IconSize.large),
            tint = Palette.accent,
        )
    }
}

/** 12:34 of 20 min */
@Composable
fun TimerText(
    timer: RunningTimer,
    style: TextStyle = MaterialTheme.typography.labelLarge,
    targetStyle: TextStyle = MaterialTheme.typography.bodySmall,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(Space.tight)) {
        Text(
            timerText(timer.total),
            Modifier.alignByBaseline(),
            color = if (timer.countsFrom == null) Palette.muted else Palette.text,
            style = style.copy(fontFeatureSettings = EQUAL_DIGITS),
        )
        Text(
            stringResource(R.string.timer_of, duration(timer.target)),
            Modifier.alignByBaseline(),
            color = Palette.muted,
            style = targetStyle,
        )
    }
}

/** The running timer on the sheet of its habit, which shows [day]. */
@Composable
fun TimerPanel(timer: RunningTimer, controls: TimerControls, day: LocalDate) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
        TimerText(
            timer,
            MaterialTheme.typography.displaySmall,
            MaterialTheme.typography.bodyLarge,
        )
        ProgressBar(timer.share)
        if (timer.day != day) Caption(stringResource(R.string.timer_counts_for, timer.day.long()))
        if (!controls.canSignal && !timer.done) Caption(stringResource(R.string.timer_no_signal))
    }
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        DeleteButton(stringResource(R.string.timer_discard)) { controls.discard(timer) }
        if (timer.countsFrom == null) {
            PanelButton(R.drawable.ic_play, stringResource(R.string.timer_resume)) {
                controls.resume(timer)
            }
        } else {
            PanelButton(R.drawable.ic_pause, stringResource(R.string.timer_pause)) {
                controls.pause(timer)
            }
        }
        Button(
            { controls.stop(timer) },
            Modifier.weight(1f).heightIn(min = Space.touchTarget),
            contentPadding = PaddingValues(horizontal = Space.gap),
        ) {
            IconAndText(R.drawable.ic_stop, stringResource(R.string.timer_stop))
        }
    }
}

/** Asks before the time of a timer is lost. */
@Composable
fun DiscardTimerDialog(controls: TimerControls) {
    controls.toConfirm?.let { discard ->
        DeleteDialog(
            stringResource(R.string.timer_discard_question),
            onDelete = discard,
            onClose = { controls.toConfirm = null },
            action = stringResource(R.string.timer_discard),
        )
    }
}

@Composable
private fun RowScope.PanelButton(@DrawableRes icon: Int, text: String, onClick: () -> Unit) {
    OutlinedButton(
        onClick,
        Modifier.weight(1f).heightIn(min = Space.touchTarget),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = Palette.text),
        contentPadding = PaddingValues(horizontal = Space.gap),
    ) {
        IconAndText(icon, text)
    }
}

@Composable
fun IconAndText(@DrawableRes icon: Int, text: String) {
    Icon(painterResource(icon), contentDescription = null, Modifier.size(IconSize.small))
    Spacer(Modifier.width(Space.tight))
    Text(text, maxLines = 1)
}
