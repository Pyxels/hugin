package de.hugin.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import de.hugin.bridge.BridgeException
import de.hugin.bridge.DescribedMeal
import de.hugin.bridge.Ingredient
import java.time.LocalDate
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/** What Claude was asked: the [answer], or why there is none. */
class MealRequest(val answer: DescribedMeal? = null, val error: Exception? = null) {
    val isWaiting
        get() = answer == null && error == null
}

/**
 * Has Claude list the foods of the meal that is being described, and puts them on the plate.
 * Outlives the activity, so that turning the phone neither sends nor adds twice.
 */
class MealReader(val claude: Claude, private val core: Core) {
    private val scope = MainScope()
    private var reading: Job? = null

    /** A JPEG. It is only ever here, in memory. */
    var photo by mutableStateOf<ByteArray?>(null)

    var request by mutableStateOf<MealRequest?>(null)
        private set

    var isAdding by mutableStateOf(false)
        private set

    /** How adding ended. */
    var added by mutableStateOf<LogMessage?>(null)
        private set

    fun send(text: String) {
        if (request?.let { it.error == null } == true) return
        val photo = photo
        request = MealRequest()
        reading = scope.launch {
            val ended =
                try {
                    val meal = claude.ask { hugin, key, agreed ->
                        hugin.describeMeal(key, agreed, text, photo, LocalDate.now())
                    }
                    MealRequest(meal)
                } catch (e: BridgeException) {
                    MealRequest(error = e)
                } catch (e: SecretUnreadable) {
                    MealRequest(error = e)
                }
            ensureActive()
            request = ended
        }
    }

    /** Gives up the answer. What it costs is noted all the same. */
    fun cancel() {
        reading?.cancel()
        request = null
    }

    /** Forgets the photo and gives up the answer. */
    fun clear() {
        cancel()
        photo = null
    }

    /** Gets ready for another meal. */
    fun start() {
        clear()
        added = null
    }

    /** Adds all [foods] or none, and once: after that only [start] allows it again. */
    fun add(foods: List<Ingredient>) {
        if (isAdding || added is LogMessage.AddedMeal) return
        isAdding = true
        scope.launch {
            added =
                try {
                    LogMessage.AddedMeal(core.write { it.addMealToPlate(foods) })
                } catch (e: BridgeException) {
                    LogMessage.Refused(e)
                }
            isAdding = false
        }
    }
}
