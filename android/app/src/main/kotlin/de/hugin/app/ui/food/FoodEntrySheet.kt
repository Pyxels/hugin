package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.plan.SheetButtons
import de.hugin.app.ui.plan.SheetTitle
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodEntrySheet
import de.hugin.bridge.Meal
import de.hugin.bridge.dayAt
import java.time.LocalDate
import java.time.LocalDateTime

/**
 * Changes the amount of something logged, or deletes it. Leads to moving it and to adjusting a
 * recipe.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FoodEntrySheet(
    core: Core,
    id: String,
    day: LocalDate,
    now: LocalDateTime,
    onMove: (ToMove) -> Unit,
    onAdjust: (Meal, FoodAmount) -> Unit,
    onClose: () -> Unit,
) {
    val loaded = core.query(id) { it.foodEntrySheet(id) }?.value
    // The sheet closes as it was: what a write changed or deleted never shows in it.
    var first by remember { mutableStateOf<FoodEntrySheet?>(null) }
    val entry = first ?: loaded?.also { first = it } ?: return
    val food = entry.food
    val input = rememberAmountInput(entry.amount)
    var deleting by rememberSaveable { mutableStateOf(false) }
    val writer = rememberSheetWriter(core, onClose)

    val amount = input.amount
    fun save() {
        if (amount != null) writer.writeAndClose { it.updateFoodEntry(id, entry.meal, amount) }
    }

    HuginSheet(
        onClose,
        writer.state,
        footer = {
            SheetButtons(
                error = null,
                onDelete = { deleting = true },
                onSave = ::save,
                canSave = amount != null,
            )
        },
    ) {
        Column {
            SheetTitle(food.name)
            Caption(MealOnDay(day, entry.meal).place.text(dayAt(now)))
        }
        AmountFields(
            writer.state,
            food,
            input,
            entry.portions,
            writer.error,
            onChange = { writer.error = null },
            onDone = ::save,
            day = core.dayWithAmount(food, amount, day, now, replace = id),
        )
        val resources = LocalResources.current
        TextButton(
            {
                // With what was typed, or it would be lost.
                amount?.let {
                    val text = resources.amount(food.id, food.base, it)
                    val from = MealOnDay(day, entry.meal)
                    onMove(ToMove(from, MovingFood(id, SavedAmount(it)), food.name, text))
                }
            },
            enabled = amount != null,
            modifier = Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(stringResource(R.string.food_move))
        }
        if (food.isRecipe) AdjustButton(amount, writer) { onAdjust(entry.meal, it) }
    }
    if (deleting) {
        DeleteDialog(
            stringResource(R.string.food_entry_delete_question, food.name),
            onDelete = { writer.writeAndClose { it.deleteFoodEntry(id) } },
            onClose = { deleting = false },
        )
    }
}
