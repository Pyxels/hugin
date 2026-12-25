package de.hugin.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodLabel
import java.time.LocalDate
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch

/** A [photo] sent to Claude, a JPEG, and the [label] on it or why there is none. */
class LabelRequest(
    val photo: ByteArray,
    val label: FoodLabel? = null,
    val error: Exception? = null,
) {
    val isWaiting
        get() = label == null && error == null
}

/**
 * Has Claude read the label for the own-food form that is open. Outlives the activity, so that
 * turning the phone does not send twice. The photo is only ever here, in memory.
 */
class LabelReader(val claude: Claude) {
    private val scope = MainScope()
    private var reading: Job? = null

    var request by mutableStateOf<LabelRequest?>(null)
        private set

    fun send(photo: ByteArray) {
        reading?.cancel()
        request = LabelRequest(photo)
        reading = scope.launch {
            request =
                try {
                    val label = claude.ask { hugin, key, agreed ->
                        hugin.readLabel(key, agreed, photo, LocalDate.now())
                    }
                    LabelRequest(photo, label)
                } catch (e: BridgeException) {
                    LabelRequest(photo, error = e)
                } catch (e: SecretUnreadable) {
                    LabelRequest(photo, error = e)
                }
        }
    }

    /** Sends a photo that failed once more. */
    fun sendAgain() {
        request?.takeUnless { it.isWaiting }?.let { send(it.photo) }
    }

    /** Forgets the photo and gives up its answer. What that costs is noted all the same. */
    fun clear() {
        reading?.cancel()
        request = null
    }
}
