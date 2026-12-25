package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.LogMessage
import de.hugin.app.LoggedName
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SheetWriter
import de.hugin.app.ui.components.asFooter
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.plan.SheetTitle
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.AddToPlate
import de.hugin.bridge.Food
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodPlace
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.PlateAnswer
import de.hugin.bridge.PlateFirst
import de.hugin.bridge.dayAt
import de.hugin.bridge.isGram
import de.hugin.bridge.startAmount
import java.io.Serializable
import java.time.LocalDateTime

/** An amount as the app saves it. */
data class SavedAmount(
    private val quantity: Double,
    private val portionName: String?,
    private val portionSize: Double?,
) : Serializable {
    constructor(
        amount: FoodAmount
    ) : this(amount.quantity, amount.portion?.name, amount.portion?.size)

    val amount: FoodAmount
        get() {
            val portion = portionName?.let { name -> portionSize?.let { FoodPortion(name, it) } }
            return FoodAmount(quantity, portion)
        }
}

/** The food in the amount sheet, with the amount that was typed in the search. */
data class OpenFood(val id: String, val typed: SavedAmount? = null) : Serializable

/**
 * Asks how much of a food to put on the plate for the [mealAtStart], also once the clock is at
 * another one. Its portions are added and changed here too. Leads to its form and to adjusting a
 * recipe.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LogFoodSheet(
    core: Core,
    open: OpenFood,
    mealAtStart: MealOnDay,
    now: LocalDateTime,
    onEditFood: (isRecipe: Boolean) -> Unit,
    onAdjust: (MealOnDay, FoodAmount) -> Unit,
    onAdded: (LogMessage.Added) -> Unit,
    onClose: () -> Unit,
) {
    val id = open.id
    val meal = rememberSaveable { mealAtStart }
    val today = dayAt(now)
    val sheet = (core.query(id) { it.foodSheet(id) } ?: return).value ?: return
    val food = sheet.food
    val input = rememberAmountInput(open.typed?.amount ?: sheet.amount)
    val writer = rememberSheetWriter(core, onClose)
    var creatingPortion by remember { mutableStateOf(false) }
    var editedPortion by remember { mutableStateOf<FoodPortion?>(null) }
    // The meal the plate is still for: asks what happens to it.
    var waits by remember { mutableStateOf<FoodPlace?>(null) }
    val amount = input.amount
    val name = amount?.let { LoggedName.Food(food.id, food.name, food.base, it) }
    fun add(first: PlateFirst? = null) {
        if (amount == null || name == null) return
        val place = meal.place
        writer.write({ it.addForMeal(AddToPlate.Food(id, amount), place, first, today) }) {
            when (it) {
                is PlateAnswer.Done -> onAdded(LogMessage.Added(name, it.change))
                is PlateAnswer.Waits -> waits = it.place
            }
            it is PlateAnswer.Done
        }
    }
    fun startFrom(portion: FoodPortion?) {
        input.set(startAmount(food.base, portion))
        writer.error = null
    }
    HuginSheet(
        onClose,
        writer.state,
        footer = {
            MainButton(
                stringResource(R.string.plate_add),
                { add() },
                Modifier.asFooter(),
                enabled = amount != null,
            )
        },
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                SheetTitle(food.name)
                Caption(food.sourceText())
            }
            if (food.isOwn || food.isProduct || food.isRecipe) {
                RoundButton(
                    R.drawable.ic_pencil,
                    stringResource(
                        when {
                            food.isOwn -> R.string.food_own_edit
                            food.isRecipe -> R.string.recipe_edit
                            else -> R.string.product_correct
                        }
                    ),
                    { onEditFood(food.isRecipe) },
                    color = Palette.track,
                )
            }
        }
        if (sheet.isDoubtful) Doubt(onCorrect = { onEditFood(food.isRecipe) })
        AmountFields(
            writer.state,
            food,
            input,
            sheet.portions,
            writer.error,
            onChange = { writer.error = null },
            onDone = { add() },
            day = core.dayWithAmount(food, amount, meal.day, now),
        ) {
            input.portion
                ?.takeUnless { isGram(food.id, it) }
                ?.let {
                    TextButton({ editedPortion = it }) {
                        Text(stringResource(R.string.food_portion_edit))
                    }
                }
            TextButton({ creatingPortion = true }) {
                Text(stringResource(R.string.food_portion_new))
            }
        }
        if (food.isRecipe) AdjustButton(amount, writer) { onAdjust(meal, it) }
    }
    if (creatingPortion || editedPortion != null) {
        PortionDialog(
            core,
            food,
            editedPortion,
            onSaved = ::startFrom,
            onDeleted = { startFrom(null) },
            onClose = {
                creatingPortion = false
                editedPortion = null
            },
        )
    }
    PlateQuestionSheet(
        core,
        waits,
        meal.place,
        name,
        now,
        onAnswer = { add(it) },
        onClose = { waits = null },
    )
}

/** Leads from the [amount] in a sheet to the ingredients in it, if there can be that much. */
@Composable
fun AdjustButton(amount: FoodAmount?, writer: SheetWriter, onAdjust: (FoodAmount) -> Unit) {
    TextButton(
        {
            val problem = amount?.problem()
            if (problem != null) writer.error = problem else amount?.let(onAdjust)
        },
        Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        enabled = amount != null,
    ) {
        Text(stringResource(R.string.adjust))
    }
}

/** The kcal of a food and its macros contradict each other. The button needs [onCorrect]. */
@Composable
fun Doubt(
    text: String = stringResource(R.string.product_doubtful),
    onCorrect: (() -> Unit)? = null,
) {
    Surface(shape = MaterialTheme.shapes.small, color = Palette.track) {
        Column(Modifier.fillMaxWidth().padding(horizontal = Space.card, vertical = Space.gap)) {
            Text(
                text,
                style = MaterialTheme.typography.bodyMedium,
            )
            if (onCorrect != null) {
                TextButton(onCorrect, contentPadding = PaddingValues()) {
                    Text(stringResource(R.string.product_correct))
                }
            }
        }
    }
}
