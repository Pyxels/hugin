package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.LabelReader
import de.hugin.app.LogMessage
import de.hugin.app.LoggedName
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.isRecipeKept
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.short
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.AddToPlate
import de.hugin.bridge.Adjusted
import de.hugin.bridge.Adjustment
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodPlace
import de.hugin.bridge.PlateAnswer
import de.hugin.bridge.PlateFirst
import de.hugin.bridge.dayAt
import de.hugin.bridge.ingredientTotals
import java.io.Serializable
import java.time.LocalDateTime
import kotlinx.coroutines.launch

/**
 * What is adjusted: the entry [id] of a [meal] in the log, else a recipe on its way to the plate.
 */
data class ToAdjust(
    val id: String,
    val meal: MealOnDay?,
    private val saved: SavedAmount,
) : Serializable {
    val amount
        get() = saved.amount
}

/**
 * Changes the ingredients of one entry of a recipe, and those of the recipe only if asked to.
 * Without a meal in the [target] it goes on the plate for [plateFor].
 */
@Composable
fun AdjustScreen(
    core: Core,
    finder: ProductFinder,
    labels: LabelReader,
    target: ToAdjust,
    plateFor: MealOnDay,
    now: LocalDateTime,
    onBack: () -> Unit,
    onSaved: (Adjusted, LogMessage.Added?) -> Unit,
) {
    val loaded =
        core.query(target) {
            if (target.meal != null) it.adjustEntry(target.id, target.amount)
            else it.adjustRecipe(target.id, target.amount)
        }
    val start = (loaded ?: return).value ?: return
    val ingredients = rememberIngredientsInput(start.ingredients)
    var updates by rememberSaveable { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var saving by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val scroll = rememberScrollState()

    // The meal the plate is still for: asks what happens to it.
    var waits by remember { mutableStateOf<FoodPlace?>(null) }
    val name = LoggedName.Food(start.recipe, start.name, FoodBase.PORTION, target.amount)
    val today = dayAt(now)
    /** False while the plate waits for another meal. */
    suspend fun write(adjustment: Adjustment, first: PlateFirst?): Boolean {
        val meal = target.meal
        if (meal != null) {
            val adjusted = core.write {
                it.saveAdjusted(target.id, meal.meal, target.amount, adjustment)
            }
            onSaved(adjusted, null)
            return true
        }
        val add = AddToPlate.Adjusted(target.id, target.amount, adjustment)
        when (val answer = core.write { it.addForMeal(add, plateFor.place, first, today) }) {
            is PlateAnswer.Waits -> {
                waits = answer.place
                return false
            }
            is PlateAnswer.Done -> {
                val change = answer.change
                val updated = adjustment.updatesRecipe && !change.isRecipeKept
                onSaved(change.adjusted, LogMessage.Added(name, change, updated))
            }
        }
        return true
    }
    fun save(first: PlateFirst? = null) {
        if (saving) return
        saving = true
        val adjustment = Adjustment(ingredients.list, updates && start.hasRecipe)
        scope.launch {
            try {
                saving = write(adjustment, first)
            } catch (e: BridgeException) {
                error = e
                saving = false
            }
        }
    }
    val back = askingBack(ingredients.list != start.ingredients || updates, onBack)
    IngredientsEditor(core, finder, labels, ingredients) {
        LaunchedEffect(ingredients.list) { error = null }
        Scaffold { padding ->
            Column(
                Modifier.fillMaxSize()
                    .padding(padding)
                    .verticalScroll(scroll)
                    .padding(Space.screen),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                SubHeader(stringResource(R.string.adjust), back)
                Column(Modifier.padding(horizontal = Space.tight)) {
                    Text(start.name, style = MaterialTheme.typography.titleMedium)
                    val meal = target.meal
                    val amount =
                        LocalResources.current.amount(
                            start.recipe,
                            FoodBase.PORTION,
                            target.amount,
                        )
                    Caption(
                        if (meal == null) amount
                        else
                            stringResource(
                                R.string.food_meal_and_amount,
                                stringResource(meal.meal.label),
                                amount,
                            )
                    )
                    if (meal != null && meal.day != today) OtherDay(meal.day)
                }
                IngredientsCard(ingredients, stringResource(R.string.adjust_none))
                TotalsCard(remember(ingredients.list) { ingredientTotals(ingredients.list) }) {
                    Text(
                        stringResource(R.string.adjust_total),
                        color = Palette.muted,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                if (start.hasRecipe) {
                    UpdateRecipe(start.weight, updates) {
                        updates = it
                        error = null
                    }
                }
                error?.let {
                    ErrorText(it.text(), Modifier.padding(horizontal = Space.tight))
                }
                Button({ save() }, Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)) {
                    Text(
                        stringResource(
                            if (target.meal != null) R.string.save else R.string.plate_add
                        )
                    )
                }
            }
        }
    }
    PlateQuestionSheet(
        core,
        waits,
        plateFor.place,
        name,
        now,
        onAnswer = { save(it) },
        onClose = { waits = null },
    )
}

/** The finished [weight] of the recipe does not follow a change, so it is named. */
@Composable
private fun UpdateRecipe(weight: Double?, isOn: Boolean, onChange: (Boolean) -> Unit) {
    HuginCard(contentPadding = PaddingValues(horizontal = Space.card, vertical = Space.gap)) {
        SwitchRow(
            stringResource(R.string.adjust_update_recipe),
            if (weight == null) stringResource(R.string.adjust_update_recipe_about)
            else stringResource(R.string.adjust_update_recipe_weight, weight.short()),
            isOn,
            onChange,
        )
    }
}

/** The entry was saved, but the recipe could not get the same change. */
@Composable
fun RecipeKeptDialog(onClose: () -> Unit) {
    AlertDialog(
        onDismissRequest = onClose,
        confirmButton = { TextButton(onClose) { Text(stringResource(R.string.ok)) } },
        text = {
            Text(
                stringResource(R.string.adjust_recipe_kept),
                style = MaterialTheme.typography.bodyLarge,
            )
        },
    )
}
