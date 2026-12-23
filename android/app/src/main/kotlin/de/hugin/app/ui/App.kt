package de.hugin.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.today.TodayScreen
import de.hugin.app.ui.weight.WeightScreen
import de.hugin.app.ui.weight.WeightSheet
import de.hugin.bridge.BridgeException
import java.time.LocalDate
import java.time.LocalDateTime

/** Every screen but Today opens from Today, and back returns there. */
private enum class Screen {
    Today,
    Weight,
}

/** Opens the core, then shows the screens, or what went wrong until the app comes back. */
@Composable
fun App(core: Core) {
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
    if (opened != null) Screens(core)
}

@Composable
private fun Screens(core: Core) {
    // The clock is read when the app comes to the front: a new morning is a new day.
    var now by remember { mutableStateOf(LocalDateTime.now()) }
    LifecycleResumeEffect(Unit) {
        now = LocalDateTime.now()
        onPauseOrDispose {}
    }
    val today = now.toLocalDate()

    var screen by rememberSaveable { mutableStateOf(Screen.Today) }
    var weightSheet by rememberSaveable { mutableStateOf<LocalDate?>(null) }

    BackHandler(screen != Screen.Today) { screen = Screen.Today }
    when (screen) {
        Screen.Today ->
            TodayScreen(
                core = core,
                now = now,
                onAdd = { weightSheet = today },
                onOpenWeight = { screen = Screen.Weight },
            )
        Screen.Weight ->
            WeightScreen(
                core = core,
                today = today,
                onBack = { screen = Screen.Today },
                onEdit = { weightSheet = it },
            )
    }
    weightSheet?.let { WeightSheet(core, it, today, onClose = { weightSheet = null }) }
}
