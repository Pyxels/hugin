package de.hugin.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodBase
import de.hugin.bridge.Hugin
import de.hugin.bridge.Meal
import java.time.LocalDate
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Long enough for a double tap. */
private val SettleTime = 600.milliseconds

/** What the screens say about the last change of the plate. */
sealed interface LogMessage {
    class Added(
        val food: String,
        val name: String,
        val base: FoodBase,
        val amount: FoodAmount,
        val entryId: String,
        val updatedRecipe: Boolean = false,
    ) : Undoable({ it.takeOffPlate(listOf(entryId)) })

    /** Several foods at once. */
    class AddedMeal(val entryIds: List<String>) : Undoable({ it.takeOffPlate(entryIds) })

    class Changed(
        val food: String,
        val name: String,
        val base: FoodBase,
        val amount: FoodAmount,
        before: FoodAmount,
        entryId: String,
    ) : Undoable({ it.updatePlateEntry(entryId, before) })

    class TakenOff(val name: String, entryId: String) : Undoable({ it.putBackOnPlate(entryId) })

    /** The whole plate. The only one that is said after Add food closed. */
    class Logged(
        val day: LocalDate,
        val meal: Meal,
        val today: LocalDate,
        val entryIds: List<String>,
    ) : Undoable({ it.undoPlateLog(entryIds) })

    class Refused(val error: BridgeException) : LogMessage
}

sealed class Undoable(val undo: (Hugin) -> Unit) : LogMessage

/**
 * Puts foods on the plate with one tap, logs the plate and undoes both. Outlives the activity, so
 * no tap is lost with it.
 */
class FoodLogger(private val core: Core) {
    private val scope = MainScope()

    var message by mutableStateOf<LogMessage?>(null)
        private set

    /** The entry that was added last, also once its message is gone. */
    var lastAdded by mutableStateOf<String?>(null)
        private set

    /** Whether a tap may still be meant for what was just added. */
    var isSettling = false
        private set

    var isLogging by mutableStateOf(false)
        private set

    fun add(food: String, name: String, base: FoodBase, amount: FoodAmount) {
        if (isSettling) return
        settle()
        write {
            val id = core.write { it.addToPlate(food, amount) }
            offerUndo(LogMessage.Added(food, name, base, amount, id))
        }
    }

    /** Adds what the meal was the day before, then calls [onAdded] before it says so. */
    fun repeat(day: LocalDate, meal: Meal, onAdded: () -> Unit) {
        if (isSettling) return
        settle()
        write {
            val ids = core.write { it.repeatMeal(day, meal) }
            if (ids.isNotEmpty()) {
                onAdded()
                offerUndo(LogMessage.AddedMeal(ids))
            }
        }
    }

    /** Logs the plate. A second tap finds it empty and says nothing. */
    fun logPlate(day: LocalDate, meal: Meal, today: LocalDate) {
        if (isLogging) return
        isLogging = true
        write {
            try {
                val ids = core.write { it.logPlate(day, meal, today) }
                if (ids.isNotEmpty()) message = LogMessage.Logged(day, meal, today, ids)
            } finally {
                isLogging = false
            }
        }
    }

    /**
     * Offers to undo what a sheet or another screen did, or what still has to be said elsewhere.
     */
    fun offerUndo(done: Undoable) {
        message = done
        when (done) {
            is LogMessage.Added -> lastAdded = done.entryId
            is LogMessage.AddedMeal -> lastAdded = done.entryIds.firstOrNull()
            else -> {}
        }
    }

    fun undo(done: Undoable) {
        clear(done)
        write { core.write(done.undo) }
    }

    /** Clears [ended], not a message that came after it. */
    fun clear(ended: LogMessage? = message) {
        if (message === ended) message = null
    }

    private fun settle() {
        isSettling = true
        scope.launch {
            delay(SettleTime)
            isSettling = false
        }
    }

    private fun write(call: suspend () -> Unit) {
        scope.launch {
            try {
                call()
            } catch (e: BridgeException) {
                message = LogMessage.Refused(e)
            }
        }
    }
}
