package de.hugin.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodBase
import de.hugin.bridge.Hugin
import de.hugin.bridge.Meal
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Long enough for a double tap, and for the list to settle after the food moved in it. */
private val SettleTime = 600.milliseconds

/** What the Add food screen says about the last log. */
sealed interface LogMessage {
    class Logged(
        val food: String,
        val name: String,
        val base: FoodBase,
        val amount: FoodAmount,
        val entryId: String,
        val updatedRecipe: Boolean = false,
    ) : Undoable

    /** Several foods at once. */
    class LoggedMeal(val meal: Meal, val entryIds: List<String>) : Undoable

    class Refused(val error: BridgeException) : LogMessage
}

sealed interface Undoable : LogMessage

/** Logs foods with one tap and undoes it. Outlives the activity, so no tap is lost with it. */
class FoodLogger(private val core: Core) {
    private val scope = MainScope()

    var message by mutableStateOf<LogMessage?>(null)
        private set

    /** Whether a tap may still be meant for what was just logged. */
    var isSettling = false
        private set

    /** Logs with [call], which returns the id of the entry. */
    fun log(
        food: String,
        name: String,
        base: FoodBase,
        amount: FoodAmount,
        call: (Hugin) -> String,
    ) {
        if (isSettling) return
        isSettling = true
        scope.launch {
            message =
                try {
                    LogMessage.Logged(food, name, base, amount, core.write(call))
                } catch (e: BridgeException) {
                    LogMessage.Refused(e)
                }
            delay(SettleTime)
            isSettling = false
        }
    }

    /** Offers to undo what a sheet or another screen logged. */
    fun offerUndo(logged: Undoable) {
        message = logged
    }

    fun undo(logged: Undoable) {
        when (logged) {
            is LogMessage.Logged -> core.send { it.deleteFoodEntry(logged.entryId) }
            is LogMessage.LoggedMeal -> core.send { it.deleteFoodEntries(logged.entryIds) }
        }
        clear(logged)
    }

    /** Clears [ended], not a message that came after it. */
    fun clear(ended: LogMessage? = message) {
        if (message === ended) message = null
    }
}
