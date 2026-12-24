package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SheetWriter
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.Food
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.isGram
import de.hugin.bridge.startAmount
import java.time.LocalDate

/**
 * Asks how much of a food to log. Its portions are added and changed here too. Leads to its form
 * and to adjusting a recipe.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LogFoodSheet(
    core: Core,
    id: String,
    meal: MealOnDay,
    today: LocalDate,
    onEditFood: (isRecipe: Boolean) -> Unit,
    onAdjust: (FoodAmount) -> Unit,
    onLogged: (Food, FoodAmount, entryId: String) -> Unit,
    onClose: () -> Unit,
) {
    val sheet = (core.query(id) { it.foodSheet(id) } ?: return).value ?: return
    val food = sheet.food
    val input = rememberAmountInput(sheet.amount)
    val writer = rememberSheetWriter(core, onClose)
    var creatingPortion by remember { mutableStateOf(false) }
    var editedPortion by remember { mutableStateOf<FoodPortion?>(null) }

    val amount = input.amount
    fun log() {
        if (amount == null) return
        writer.writeAndClose({ onLogged(food, amount, it) }) {
            it.logFood(meal.day, meal.meal, id, amount, today)
        }
    }
    fun startFrom(portion: FoodPortion?) {
        input.set(startAmount(food.base, portion))
        writer.error = null
    }

    HuginSheet(onClose, writer.state) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(
                    food.name,
                    Modifier.semantics { heading() },
                    style = MaterialTheme.typography.titleLarge,
                )
                Text(
                    stringResource(R.string.food_add_to, stringResource(meal.meal.label)),
                    color = Palette.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
                if (meal.day != today) OtherDay(meal.day)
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
            onUnit = { startFrom(it) },
            onDone = ::log,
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
        if (food.isRecipe) AdjustButton(amount, writer, onAdjust)
        Button(
            ::log,
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = amount != null,
        ) {
            Text(stringResource(R.string.food_log))
        }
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
}

/** Leads from the [amount] in a sheet to the ingredients in it, if it can be logged. */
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
