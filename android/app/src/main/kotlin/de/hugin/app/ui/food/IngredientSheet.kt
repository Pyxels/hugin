package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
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
import de.hugin.app.ui.components.rememberSheetCloser
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Ingredient
import de.hugin.bridge.startAmount

/**
 * Asks how much of the food [id] a recipe or an entry of one gets. Its portions are not changed
 * here: recipes follow them at once, but the list that is being filled does not.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NewIngredientSheet(
    core: Core,
    id: String,
    onPicked: (Ingredient) -> Unit,
    onClose: () -> Unit,
) {
    val sheet = (core.query(id) { it.foodSheet(id) } ?: return).value ?: return
    val input = rememberAmountInput(sheet.amount)
    var error by remember { mutableStateOf<BridgeException?>(null) }
    val closer = rememberSheetCloser(onClose)
    val amount = input.amount
    fun add() {
        if (amount == null) return
        error = amount.problem()
        if (error == null) closer.close { onPicked(Ingredient(sheet.food, amount)) }
    }
    HuginSheet(onClose, closer.state) {
        Title(sheet.food.name)
        if (sheet.isDoubtful) Doubt()
        AmountFields(
            closer.state,
            sheet.food,
            input,
            sheet.portions,
            error,
            onChange = { error = null },
            onUnit = {
                input.set(startAmount(sheet.food.base, it))
                error = null
            },
            onDone = ::add,
        )
        Button(
            ::add,
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = amount != null,
        ) {
            Text(stringResource(R.string.ingredient_add_done))
        }
    }
}

/** Changes how much of an [ingredient] there is, or removes it. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun IngredientSheet(
    core: Core,
    ingredient: Ingredient,
    onChange: (Ingredient) -> Unit,
    onRemove: () -> Unit,
    onClose: () -> Unit,
) {
    // The sheet closes as it was opened.
    val start = remember { ingredient }
    val food = start.food
    val portions = core.query(start) { it.ingredientPortions(start) }?.value ?: return
    val input = rememberAmountInput(start.amount)
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var removing by rememberSaveable { mutableStateOf(false) }
    val closer = rememberSheetCloser(onClose)
    val amount = input.amount
    fun change() {
        if (amount == null) return
        error = amount.problem()
        if (error == null) closer.close { onChange(Ingredient(food, amount)) }
    }
    HuginSheet(onClose, closer.state) {
        Title(food.name)
        AmountFields(
            closer.state,
            food,
            input,
            portions,
            error,
            onChange = { error = null },
            onUnit = {
                input.set(startAmount(food.base, it))
                error = null
            },
            onDone = ::change,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            DeleteButton(stringResource(R.string.ingredient_remove)) { removing = true }
            Button(
                ::change,
                Modifier.weight(1f).heightIn(min = Space.touchTarget),
                enabled = amount != null,
            ) {
                Text(stringResource(R.string.ok))
            }
        }
    }
    if (removing) {
        DeleteDialog(
            stringResource(R.string.ingredient_remove_question, food.name),
            onDelete = onRemove,
            onClose = { removing = false },
            action = stringResource(R.string.ingredient_remove),
        )
    }
}

@Composable
private fun Title(food: String) {
    Text(
        food,
        Modifier.semantics { heading() },
        style = MaterialTheme.typography.titleLarge,
    )
}
