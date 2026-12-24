package de.hugin.app.ui.food

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.LabelReader
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.ui.components.SubHeader
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.Hugin
import de.hugin.bridge.Ingredient
import java.io.Serializable

private sealed interface Step : Serializable {
    data object Search : Step

    data object Barcode : Step

    data class NewFood(val start: ProductStart?) : Step
}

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
    var step by rememberSaveable { mutableStateOf<Step>(Step.Search) }
    var asked by rememberSaveable { mutableStateOf<String?>(null) }
    val states = rememberSaveableStateHolder()
    fun go(next: Step) {
        finder.clear()
        if (step != Step.Search) states.removeState(step.toString())
        step = next
    }
    fun ask(id: String) {
        go(Step.Search)
        asked = id
    }
    fun openFound(found: FoodLookup) =
        when (found) {
            is FoodLookup.Food -> ask(found.id)
            is FoodLookup.Form -> go(Step.NewFood(ProductStart(found.code, found.prefill)))
        }
    fun back() =
        when {
            asked != null -> asked = null
            step != Step.Search -> go(Step.Search)
            else -> {
                finder.clear()
                onClose()
            }
        }
    BackHandler(onBack = ::back)
    val title =
        when {
            swapped != null -> R.string.describe_swap
            isMeal -> R.string.describe_add
            else -> R.string.ingredient_add
        }
    val shown = step
    states.SaveableStateProvider(shown.toString()) {
        when (shown) {
            Step.Search -> {
                finder.OnFound(::openFound)
                FoodSearch(
                    core,
                    finder,
                    // A recipe can be part of a meal, but not of another recipe.
                    search = if (isMeal) Hugin::searchFoods else Hugin::searchIngredients,
                    onAdd = null,
                    onOpen = { ask(it.id) },
                    ways =
                        listOf(
                            Way(R.drawable.ic_barcode, R.string.barcode) { go(Step.Barcode) },
                            Way(R.drawable.ic_own_food, R.string.food_own) {
                                go(Step.NewFood(null))
                            },
                        ),
                    header = { SubHeader(stringResource(title), ::back) },
                )
            }
            Step.Barcode ->
                BarcodeScreen(
                    finder = finder,
                    isOpen = { step == Step.Barcode },
                    onBack = ::back,
                    onFound = ::openFound,
                    onByHand = { code -> go(Step.NewFood(code?.let { ProductStart(it) })) },
                )
            is Step.NewFood ->
                FoodFormScreen(
                    core = core,
                    labels = labels,
                    id = null,
                    start = shown.start,
                    onBack = ::back,
                    onSaved = ::ask,
                )
        }
    }
    asked?.let {
        key(it) { NewIngredientSheet(core, it, swapped, onPicked, onClose = { asked = null }) }
    }
}
