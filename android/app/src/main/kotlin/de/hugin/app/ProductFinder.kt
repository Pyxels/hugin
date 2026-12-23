package de.hugin.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.Hugin
import de.hugin.bridge.ProductHit
import de.hugin.bridge.readCode
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/** What was asked, a barcode or a search text, and the answer once it is there. */
data class Asked<out T : Any>(
    val text: String,
    val answer: T? = null,
    val error: BridgeException? = null,
) {
    val isWaiting
        get() = answer == null && error == null
}

/**
 * Finds products, on the phone and at Open Food Facts. Outlives the activity, so that turning the
 * phone does not ask twice.
 */
class ProductFinder(private val core: Core, private val version: String) {
    private val scope = MainScope()
    private var looking: Job? = null
    private var searching: Job? = null

    /** The codes looked up since the last [clear], which the camera does not ask for again. */
    private val asked = mutableSetOf<String>()

    var lookup by mutableStateOf<Asked<FoodLookup>?>(null)
        private set

    /** Stays until the next search: the screen shows it while its text is still there. */
    var search by mutableStateOf<Asked<List<ProductHit>>?>(null)
        private set

    /**
     * Looks up what the camera read, unless that was done before: it reads a code many times a
     * second, also after a failure. Returns whether it does.
     */
    fun scan(text: String): Boolean {
        val isBusy = lookup.let { it != null && it.error == null }
        if (isBusy || code(text) in asked) return false
        lookUp(text)
        return true
    }

    /** Looks up a code that was typed, or one again. */
    fun lookUp(text: String) {
        asked += code(text)
        lookUp(text) { it.scanCode(version, text) }
    }

    /** The camera and the user can spell the same code differently. */
    private fun code(text: String) = readCode(text) ?: text

    fun pick(hit: ProductHit) = lookUp(hit.code) { it.pickProduct(version, hit.code) }

    private fun lookUp(text: String, call: (Hugin) -> FoodLookup) {
        if (lookup?.text == text && lookup?.isWaiting == true) return
        looking?.cancel()
        lookup = Asked(text)
        looking = scope.launch {
            lookup =
                try {
                    Asked(text, core.writeOverNetwork(call))
                } catch (e: BridgeException) {
                    ensureActive()
                    Asked(text, error = e)
                }
        }
    }

    fun search(text: String) {
        searching?.cancel()
        search = Asked(text)
        searching = scope.launch {
            search =
                try {
                    Asked(text, core.read { it.searchProducts(version, text) })
                } catch (e: BridgeException) {
                    ensureActive()
                    Asked(text, error = e)
                }
        }
    }

    /** Forgets the [lookup], also one that still runs: its product stays on the phone. */
    fun clear() {
        looking?.cancel()
        lookup = null
        asked.clear()
    }
}
