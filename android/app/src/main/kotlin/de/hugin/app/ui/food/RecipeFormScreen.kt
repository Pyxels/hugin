package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import de.hugin.app.Core
import de.hugin.app.LabelReader
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.asInput
import de.hugin.app.ui.components.DecimalField
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.ScrollToProblem
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodBase
import de.hugin.bridge.RecipeDraft
import de.hugin.bridge.RecipeTotals
import de.hugin.bridge.recipeTotals
import kotlinx.coroutines.launch

/**
 * Creates a recipe, from what a [meal] holds if there is one, or changes or deletes that of [id].
 */
@Composable
fun RecipeFormScreen(
    core: Core,
    finder: ProductFinder,
    labels: LabelReader,
    id: String?,
    meal: MealOnDay?,
    onBack: () -> Unit,
    onSaved: (id: String) -> Unit,
) {
    val draft =
        when {
            id != null -> (core.query(id) { it.recipeDraft(id) } ?: return).value ?: return
            meal != null ->
                (core.query(meal) { it.recipeFromMeal(meal.day, meal.meal) } ?: return).value
            else -> RecipeDraft("", emptyList(), 1.0, null)
        }
    Form(core, finder, labels, id, draft, onBack, onSaved)
}

/** Starts from [draft], whatever it is later. */
@Composable
private fun Form(
    core: Core,
    finder: ProductFinder,
    labels: LabelReader,
    id: String?,
    draft: RecipeDraft,
    onBack: () -> Unit,
    onSaved: (id: String) -> Unit,
) {
    var name by rememberSaveable { mutableStateOf(draft.name) }
    var portions by rememberSaveable { mutableStateOf(draft.portions.asInput()) }
    var weight by rememberSaveable { mutableStateOf(draft.weight?.asInput().orEmpty()) }
    val ingredients = rememberIngredientsInput(draft.ingredients)

    var missesPortions by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var saving by remember { mutableStateOf(false) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val scroll = rememberScrollState()
    var asksName by rememberSaveable { mutableStateOf(name.isEmpty()) }

    val count = portions.toDoubleOrNull()?.takeIf { it > 0 }
    val filled = count?.let { RecipeDraft(name, ingredients.list, it, weight.toDoubleOrNull()) }
    fun edited() {
        missesPortions = false
        error = null
    }
    fun save() {
        if (saving) return
        if (filled == null) {
            missesPortions = true
            return
        }
        saving = true
        scope.launch {
            try {
                val saved = core.write { hugin ->
                    if (id == null) hugin.createRecipe(filled)
                    else id.also { hugin.updateRecipe(it, filled) }
                }
                onSaved(saved)
            } catch (e: BridgeException) {
                error = e
                saving = false
            }
        }
    }

    val hasInput =
        name != draft.name ||
            portions != draft.portions.asInput() ||
            weight != draft.weight?.asInput().orEmpty() ||
            ingredients.list != draft.ingredients
    val back = askingBack(hasInput, onBack)
    IngredientsEditor(core, finder, labels, ingredients) {
        LaunchedEffect(ingredients.list) { edited() }
        val focus = remember { FocusRequester() }
        LaunchedEffect(focus) {
            if (asksName) focus.requestFocus()
            asksName = false
        }
        Scaffold { padding ->
            Column(
                Modifier.fillMaxSize()
                    .padding(padding)
                    .consumeWindowInsets(padding)
                    .imePadding()
                    .verticalScroll(scroll)
                    .padding(Space.screen),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                SubHeader(
                    stringResource(if (id == null) R.string.recipe_new else R.string.recipe_edit),
                    back,
                )
                HuginCard {
                    OutlinedTextField(
                        name,
                        {
                            name = it
                            edited()
                        },
                        Modifier.fillMaxWidth().focusRequester(focus),
                        label = { Text(stringResource(R.string.food_name)) },
                        singleLine = true,
                        keyboardOptions =
                            KeyboardOptions(
                                capitalization = KeyboardCapitalization.Sentences,
                                imeAction = ImeAction.Next,
                            ),
                        shape = MaterialTheme.shapes.small,
                    )
                    DecimalField(
                        portions,
                        stringResource(R.string.recipe_portions),
                        suffix = "",
                        onChange = {
                            portions = it
                            edited()
                        },
                        Modifier.fillMaxWidth(),
                        isError = missesPortions,
                    )
                    DecimalField(
                        weight,
                        stringResource(R.string.recipe_weight),
                        stringResource(R.string.food_unit_g),
                        onChange = {
                            weight = it
                            edited()
                        },
                        Modifier.fillMaxWidth(),
                        imeAction = ImeAction.Done,
                    )
                    Text(
                        stringResource(R.string.recipe_weight_about),
                        color = Palette.muted,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                IngredientsCard(ingredients, stringResource(R.string.ingredients_none))
                if (filled != null && ingredients.list.isNotEmpty()) {
                    RecipeTotalsCard(remember(filled) { recipeTotals(filled) })
                }
                if (id != null) {
                    Text(
                        stringResource(R.string.recipe_follows),
                        Modifier.padding(horizontal = Space.tight),
                        color = Palette.muted,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                val problem =
                    if (missesPortions) stringResource(R.string.recipe_portions_missing)
                    else error?.text()
                ScrollToProblem(problem, scroll)
                problem?.let {
                    ErrorText(it, Modifier.padding(horizontal = Space.tight))
                }
                Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                    if (id != null) DeleteButton { deleting = true }
                    Button(::save, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                        Text(stringResource(R.string.save))
                    }
                }
            }
        }
    }
    if (deleting && id != null) {
        DeleteDialog(
            stringResource(R.string.recipe_delete_question, draft.name),
            onDelete = {
                core.send { it.deleteRecipe(id) }
                onBack()
            },
            onClose = { deleting = false },
        )
    }
}

/** For one portion, or for 100 g of a recipe with a weight. */
@Composable
private fun RecipeTotalsCard(totals: RecipeTotals) {
    var base by rememberSaveable { mutableStateOf(FoodBase.PORTION) }
    val per100G = totals.per100G
    TotalsCard(per100G.takeIf { base == FoodBase.GRAM } ?: totals.portion) {
        if (per100G == null) {
            Text(
                stringResource(R.string.recipe_per_portion),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
        } else {
            PillPicker(
                listOf(FoodBase.PORTION, FoodBase.GRAM),
                base,
                label = { stringResource(it.label) },
                onPick = { base = it },
            )
        }
    }
}
