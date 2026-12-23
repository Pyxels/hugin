package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodEntrySheet
import de.hugin.bridge.Meal
import de.hugin.bridge.startAmount

/** Changes the amount or meal of something logged, or deletes it. Leads to adjusting a recipe. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FoodEntrySheet(
    core: Core,
    id: String,
    onAdjust: (Meal, FoodAmount) -> Unit,
    onClose: () -> Unit,
) {
    val loaded = core.query(id) { it.foodEntrySheet(id) }?.value
    // The sheet closes as it was: what a write changed or deleted never shows in it.
    var first by remember { mutableStateOf<FoodEntrySheet?>(null) }
    val entry = first ?: loaded?.also { first = it } ?: return
    val food = entry.food
    val input = rememberAmountInput(entry.amount)
    var meal by rememberSaveable { mutableStateOf(entry.meal) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val writer = rememberSheetWriter(core, onClose)

    val amount = input.amount
    fun save() {
        if (amount != null) writer.writeAndClose { it.updateFoodEntry(id, meal, amount) }
    }

    HuginSheet(onClose, writer.state) {
        Text(
            food.name,
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        PillPicker(
            Meal.entries,
            meal,
            label = { stringResource(it.label) },
            onPick = { meal = it },
        )
        AmountFields(
            writer.state,
            food,
            input,
            entry.portions,
            writer.error,
            onChange = { writer.error = null },
            onUnit = {
                input.set(startAmount(food.base, it))
                writer.error = null
            },
            onDone = ::save,
        )
        if (food.isRecipe) AdjustButton(amount, writer) { onAdjust(meal, it) }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            DeleteButton { deleting = true }
            Button(
                ::save,
                Modifier.weight(1f).heightIn(min = Space.touchTarget),
                enabled = amount != null,
            ) {
                Text(stringResource(R.string.save))
            }
        }
    }
    if (deleting) {
        DeleteDialog(
            stringResource(R.string.food_entry_delete_question, food.name),
            onDelete = { writer.writeAndClose { it.deleteFoodEntry(id) } },
            onClose = { deleting = false },
        )
    }
}
