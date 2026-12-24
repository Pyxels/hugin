package de.hugin.app.ui.plan

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import de.hugin.app.Core
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanItem
import java.time.LocalDate
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/**
 * Adds a week to the plan, or starts one, and hands its Monday to [onAdded]. The second of a double
 * tap is ignored, or there would be two.
 */
@Composable
fun rememberAddWeek(core: Core, today: LocalDate, onAdded: (LocalDate) -> Unit): () -> Unit {
    val scope = rememberCoroutineScope()
    val added by rememberUpdatedState(onAdded)
    var isAdding by remember { mutableStateOf(false) }
    return {
        if (!isAdding) {
            isAdding = true
            scope.launch {
                try {
                    val monday = core.write { hugin ->
                        hugin.changePlan(PlanChange.AddWeek, today)
                        val weeks = hugin.planOverview(today).items
                        weeks.filterIsInstance<PlanItem.Week>().last().week.monday
                    }
                    ensureActive()
                    added(monday)
                } catch (e: BridgeException) {
                    ensureActive()
                    core.fail(e)
                }
                // Until the next screen or week takes the taps.
                delay(SETTLE_MILLIS)
                isAdding = false
            }
        }
    }
}
