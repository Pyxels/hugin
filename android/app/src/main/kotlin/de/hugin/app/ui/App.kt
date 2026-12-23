package de.hugin.app.ui

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Backup
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.BottomBar
import de.hugin.app.ui.components.Tab
import de.hugin.app.ui.habits.HabitFormScreen
import de.hugin.app.ui.habits.HabitSheet
import de.hugin.app.ui.habits.HabitsScreen
import de.hugin.app.ui.settings.SettingsScreen
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.today.TodayScreen
import de.hugin.app.ui.weight.WeightScreen
import de.hugin.app.ui.weight.WeightSheet
import de.hugin.bridge.BridgeException
import java.io.Serializable
import java.time.LocalDate
import java.time.LocalDateTime

/** Today is at the bottom of the back stack, the Habits tab over it, and the others over a tab. */
private sealed interface Screen : Serializable {
    data object Today : Screen

    data object Habits : Screen

    data object Weight : Screen

    data object Settings : Screen

    /** [id] is null for a new habit. */
    data class HabitForm(val id: String?) : Screen
}

/** What the habit sheet shows. The day stays when midnight passes. */
private data class HabitOnDay(val id: String, val day: LocalDate) : Serializable

private fun Screen.isTab() = this == Screen.Today || this == Screen.Habits

/** Opens the core, then shows the screens, or what went wrong until the app comes back. */
@Composable
fun App(core: Core, backup: Backup) {
    val opened = core.query {}
    val failure by core.failure.collectAsStateWithLifecycle()
    LifecycleResumeEffect(core) {
        core.retry()
        onPauseOrDispose {}
    }
    failure?.let {
        Text(
            stringResource(
                R.string.read_failed,
                (it as? BridgeException.Store)?.v1 ?: it.toString(),
            ),
            Modifier.safeDrawingPadding().padding(Space.screen),
        )
        return
    }
    if (opened != null) Screens(core, backup)
}

@Composable
private fun Screens(core: Core, backup: Backup) {
    val now = currentTime()
    val today = now.toLocalDate()

    var stack by rememberSaveable { mutableStateOf<List<Screen>>(listOf(Screen.Today)) }
    var weightSheet by rememberSaveable { mutableStateOf<LocalDate?>(null) }
    var habitSheet by rememberSaveable { mutableStateOf<HabitOnDay?>(null) }
    // Keeps the scroll position and choices of the screens under the current one, and of the tabs.
    val states = rememberSaveableStateHolder()

    fun show(next: List<Screen>) {
        (stack - next.toSet())
            .filterNot { it.isTab() }
            .forEach { states.removeState(it.toString()) }
        stack = next
    }
    fun open(screen: Screen) {
        if (stack.last() != screen) show(stack + screen)
    }
    fun openTab(tab: Tab) =
        show(
            when (tab) {
                Tab.Today -> listOf(Screen.Today)
                Tab.Habits -> listOf(Screen.Today, Screen.Habits)
            }
        )
    val back = { if (stack.size > 1) show(stack.dropLast(1)) }
    val bottomBar =
        @Composable { tab: Tab ->
            BottomBar(tab, onTab = ::openTab, onAdd = { weightSheet = today })
        }

    BackHandler(stack.size > 1, back)
    val screen = stack.last()
    states.SaveableStateProvider(screen.toString()) {
        when (screen) {
            Screen.Today ->
                TodayScreen(
                    core = core,
                    now = now,
                    bottomBar = { bottomBar(Tab.Today) },
                    onOpenWeight = { open(Screen.Weight) },
                    onOpenHabit = { id, day -> habitSheet = HabitOnDay(id, day) },
                    onOpenHabits = { openTab(Tab.Habits) },
                    onNewHabit = { open(Screen.HabitForm(id = null)) },
                    onOpenSettings = {
                        backup.clear()
                        open(Screen.Settings)
                    },
                )
            Screen.Habits ->
                HabitsScreen(
                    core = core,
                    today = today,
                    bottomBar = { bottomBar(Tab.Habits) },
                    onOpen = { id, day -> habitSheet = HabitOnDay(id, day) },
                    onEdit = { open(Screen.HabitForm(it)) },
                    onNew = { open(Screen.HabitForm(id = null)) },
                )
            Screen.Weight ->
                WeightScreen(
                    core = core,
                    today = today,
                    onBack = back,
                    onEdit = { weightSheet = it },
                )
            Screen.Settings -> SettingsScreen(core, backup, today, onBack = back)
            is Screen.HabitForm ->
                HabitFormScreen(
                    core = core,
                    id = screen.id,
                    today = today,
                    onBack = back,
                    onDeleted = { show(stack.filter { it.isTab() }) },
                )
        }
    }
    weightSheet?.let { WeightSheet(core, it, today, onClose = { weightSheet = null }) }
    habitSheet?.let { (id, day) ->
        HabitSheet(
            core = core,
            id = id,
            day = day,
            today = today,
            onEdit = {
                habitSheet = null
                open(Screen.HabitForm(id))
            },
            onClose = { habitSheet = null },
        )
    }
}

/** The time, read every minute and whenever the clock is set, so a new day shows at midnight. */
@Composable
private fun currentTime(): LocalDateTime {
    val context = LocalContext.current
    var now by remember { mutableStateOf(LocalDateTime.now()) }
    LifecycleResumeEffect(context) {
        now = LocalDateTime.now()
        val clock =
            object : BroadcastReceiver() {
                override fun onReceive(context: Context, intent: Intent) {
                    now = LocalDateTime.now()
                }
            }
        val filter = IntentFilter(Intent.ACTION_TIME_TICK)
        filter.addAction(Intent.ACTION_TIME_CHANGED)
        filter.addAction(Intent.ACTION_TIMEZONE_CHANGED)
        context.registerReceiver(clock, filter)
        onPauseOrDispose { context.unregisterReceiver(clock) }
    }
    return now
}
