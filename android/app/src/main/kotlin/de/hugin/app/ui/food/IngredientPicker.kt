package de.hugin.app.ui.food

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.LabelReader
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.MovingScreens
import de.hugin.app.ui.components.SubHeader
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.Hugin
import de.hugin.bridge.Ingredient
import java.io.Serializable
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

private sealed interface Step : Serializable {
    data object Search : Step

    data object Barcode : Step

    data class NewFood(val start: ProductStart?, val name: String = "") : Step
}

/** A [step] under the [key] of its state: 0 for the search, a new one for each other opened. */
private data class OpenStep(val step: Step, val key: Int) : Serializable

/**
 * Finds a food for a recipe or a meal ([isMeal]) as the Add food screen does, and asks for its
 * amount. One that takes the place of the [swapped] food starts with the amount of that.
 */
@Composable
fun IngredientPicker(
    core: Core,
    finder: ProductFinder,
    labels: LabelReader,
    isMeal: Boolean,
    swapped: Ingredient?,
    onPicked: (Ingredient) -> Unit,
    onClose: () -> Unit,
) {
    var open by rememberSaveable { mutableStateOf(OpenStep(Step.Search, 0)) }
    var opened by rememberSaveable { mutableIntStateOf(0) }
    var asked by rememberSaveable { mutableStateOf<String?>(null) }
    val states = rememberSaveableStateHolder()
    fun go(next: Step) {
        finder.clear()
        if (open.key != 0) states.removeState(open.key)
        open = if (next == Step.Search) OpenStep(next, 0) else OpenStep(next, ++opened)
    }
    fun ask(id: String) {
        go(Step.Search)
        asked = id
    }
    val scope = rememberCoroutineScope()
    var isSwapping by remember { mutableStateOf(false) }
    /** Takes the food at once: the amount stays. */
    fun swap(old: Ingredient, id: String, amount: FoodAmount) {
        if (isSwapping) return
        isSwapping = true
        scope.launch {
            val food =
                try {
                    core.read { it.swapSheet(old, id) }?.food
                } catch (_: BridgeException) {
                    null
                }
            ensureActive()
            isSwapping = false
            // Its sheet says what is wrong with it.
            if (food == null) ask(id) else onPicked(Ingredient(food, amount))
        }
    }
    fun openFound(found: FoodLookup) =
        when (found) {
            is FoodLookup.Food -> ask(found.id)
            is FoodLookup.Form -> go(Step.NewFood(ProductStart(found.code, found.prefill)))
        }
    fun back() =
        when {
            asked != null -> asked = null
            open.key != 0 -> go(Step.Search)
            else -> {
                finder.clear()
                onClose()
            }
        }
    val title =
        when {
            isMeal -> R.string.describe_add
            else -> R.string.ingredient_add
        }
    MovingScreens(
        open,
        previous = OpenStep(Step.Search, 0).takeIf { open.key != 0 },
        onBack = ::back,
        id = { it.key },
        direction = { _, to -> if (to.key == 0) -1 else 1 },
    ) { shown ->
        states.SaveableStateProvider(shown.key) {
            when (val step = shown.step) {
                Step.Search -> {
                    finder.OnFound(::openFound)
                    // A recipe can be part of a meal, but not of another recipe.
                    val search = { hugin: Hugin, text: String ->
                        val foods =
                            when {
                                swapped != null -> hugin.searchSwap(swapped, text)
                                isMeal -> hugin.searchFoods(text)
                                else -> hugin.searchIngredients(text)
                            }
                        ToAdd(emptyList(), foods)
                    }
                    val start = core.query(swapped, isMeal) { search(it, "") }
                    FoodSearch(
                        core,
                        finder,
                        start?.value,
                        search,
                        onAdd = null,
                        onOpen = { food ->
                            val typed = food.typed
                            if (swapped == null || typed == null) ask(food.id)
                            else swap(swapped, food.id, typed.amount)
                        },
                        onNewFood = { go(Step.NewFood(null, it)) },
                        ways =
                            listOf(
                                Way(R.drawable.ic_barcode, R.string.barcode) { go(Step.Barcode) },
                                Way(R.drawable.ic_own_food, R.string.food_own_new) {
                                    go(Step.NewFood(null))
                                },
                            ),
                        title = stringResource(R.string.food_recent),
                        header = {
                            if (swapped == null) SubHeader(stringResource(title), ::back)
                            else {
                                val amount =
                                    LocalResources.current.amount(
                                        swapped.food.id,
                                        swapped.food.base,
                                        swapped.amount,
                                    )
                                SubHeader(
                                    stringResource(R.string.describe_swap, swapped.food.name),
                                    ::back,
                                    about = stringResource(R.string.describe_swap_about, amount),
                                )
                            }
                        },
                    )
                }
                Step.Barcode ->
                    BarcodeScreen(
                        finder = finder,
                        isOpen = { open == shown },
                        onBack = ::back,
                        onFound = ::openFound,
                        onByHand = { code -> go(Step.NewFood(code?.let { ProductStart(it) })) },
                    )
                is Step.NewFood ->
                    FoodFormScreen(
                        core = core,
                        labels = labels,
                        id = null,
                        start = step.start,
                        name = step.name,
                        onBack = ::back,
                        // The form can still be saving when it is left.
                        onSaved = { if (open == shown) ask(it) },
                    )
            }
        }
    }
    // The sheet gets Back itself only once its window is up.
    BackHandler(asked != null) { asked = null }
    asked?.let {
        key(it) { NewIngredientSheet(core, it, swapped, onPicked, onClose = { asked = null }) }
    }
}
