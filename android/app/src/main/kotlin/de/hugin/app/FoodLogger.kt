package de.hugin.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import de.hugin.bridge.AddToPlate
import de.hugin.bridge.Adjusted
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodNames
import de.hugin.bridge.FoodPlace
import de.hugin.bridge.Hugin
import de.hugin.bridge.MovedFood
import de.hugin.bridge.PlateAnswer
import de.hugin.bridge.PlateChange
import de.hugin.bridge.PlateFirst
import java.time.LocalDate
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Long enough for a double tap. */
private val SettleTime = 600.milliseconds

/** How a message names what it is about. */
sealed interface LoggedName {
    class Food(
        val id: String,
        val name: String,
        val base: FoodBase,
        val amount: FoodAmount,
    ) : LoggedName

    class Foods(val names: FoodNames) : LoggedName
}

/** What goes on the plate for a day and meal. */
class NewOnPlate(val add: AddToPlate, val name: LoggedName, val place: FoodPlace)

/** What the screens say about the last change of the plate or the log. */
sealed interface LogMessage {
    class Added(
        val name: LoggedName,
        val change: PlateChange,
        val updatedRecipe: Boolean = false,
    ) : Undoable({ it.undoPlateChange(change) })

    class Changed(val name: LoggedName.Food, before: FoodAmount, entryId: String) :
        Undoable({ it.updatePlateEntry(entryId, before) })

    class TakenOff(val name: String, entryId: String) : Undoable({ it.putBackOnPlate(entryId) })

    /** The whole plate. The only one that is said after Add food or the plate closed. */
    class Logged(val place: FoodPlace, val today: LocalDate, val entryIds: List<String>) :
        Undoable({ it.undoPlateLog(entryIds) })

    /** A meal, or a food of one. */
    class Moved(val moved: MovedFood, val today: LocalDate) : Undoable({ it.undoMove(moved) })

    class Refused(val error: BridgeException) : LogMessage
}

sealed class Undoable(val undo: (Hugin) -> Unit) : LogMessage

/** What was to be [added] while the plate is for the meal [on]. Nothing of it is written yet. */
class PlateQuestion(val added: NewOnPlate, val on: FoodPlace, val today: LocalDate)

/**
 * Puts foods on the plate with one tap, logs the plate and undoes both. Outlives the activity, so
 * no tap is lost with it.
 */
class FoodLogger(private val core: Core) {
    private val scope = MainScope()

    var message by mutableStateOf<LogMessage?>(null)
        private set

    /** Asked while a plate for another meal waits. */
    var question by mutableStateOf<PlateQuestion?>(null)
        private set

    /** The entry that was added last, also once its message is gone. */
    var lastAdded by mutableStateOf<String?>(null)
        private set

    /** Whether a tap may still be meant for what was just added. */
    var isSettling = false
        private set

    var isLogging by mutableStateOf(false)
        private set

    fun add(new: NewOnPlate, today: LocalDate) {
        if (isSettling || question != null) return
        settle()
        add(new, today, first = null)
    }

    /** Adds what the [asked] question was about. */
    fun answer(asked: PlateQuestion, first: PlateFirst) = add(asked.added, asked.today, first)

    /** Ends the [asked] question, not one that came after it. */
    fun endQuestion(asked: PlateQuestion) {
        if (question === asked) question = null
    }

    private fun add(new: NewOnPlate, today: LocalDate, first: PlateFirst?) = write {
        when (val answer = core.write { it.addForMeal(new.add, new.place, first, today) }) {
            is PlateAnswer.Done -> offerUndo(LogMessage.Added(new.name, answer.change))
            is PlateAnswer.Waits -> question = PlateQuestion(new, answer.place, today)
        }
    }

    /** Logs the plate, which is for the [place]. A second tap finds it empty and says nothing. */
    fun logPlate(place: FoodPlace, today: LocalDate) {
        if (isLogging) return
        isLogging = true
        write {
            try {
                val ids = core.write { it.logPlate(place.day, place.meal, today) }
                if (ids.isNotEmpty()) message = LogMessage.Logged(place, today, ids)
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
        if (done is LogMessage.Added) lastAdded = done.change.entries.firstOrNull()
    }

    /** Takes a food off the plate. The next one moves under the finger, so a second tap is lost. */
    fun takeOff(entryId: String, name: String) {
        if (isSettling) return
        settle()
        write {
            core.write { it.takeOffPlate(listOf(entryId)) }
            offerUndo(LogMessage.TakenOff(name, entryId))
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
                core.report(e) { message = LogMessage.Refused(it) }
            }
        }
    }
}

/** Whether a recipe was to get a change and could not. */
val PlateChange.isRecipeKept
    get() = adjusted == Adjusted.RECIPE_KEPT
