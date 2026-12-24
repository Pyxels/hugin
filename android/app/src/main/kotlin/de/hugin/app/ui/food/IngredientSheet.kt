package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import de.hugin.bridge.estimateAgain
import de.hugin.bridge.startAmount

/**
 * Asks how much of the food [id] a recipe, an entry of one or a meal gets. Its portions are not
 * changed here: recipes follow them at once, but the list that is being filled does not. Starts
 * with the amount of the [swapped] food if there is one.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NewIngredientSheet(
    core: Core,
    id: String,
    swapped: Ingredient?,
    onPicked: (Ingredient) -> Unit,
    onClose: () -> Unit,
) {
    val loaded =
        core.query(id, swapped) {
            if (swapped == null) it.foodSheet(id) else it.swapSheet(swapped, id)
        }
    val sheet = (loaded ?: return).value ?: return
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
            Text(
                stringResource(
                    if (swapped == null) R.string.ingredient_add_done
                    else R.string.describe_swap_done
                )
            )
        }
    }
}

/**
 * Changes how much of the food [listed] there is, or removes it. With [onSwap] it leads to another
 * food for its place, and one that Claude described can have the values of Claude.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun IngredientSheet(
    core: Core,
    listed: ListedFood,
    onChange: (Ingredient) -> Unit,
    onSwap: ((Ingredient) -> Unit)?,
    onRemove: () -> Unit,
    onClose: () -> Unit,
) {
    // The sheet closes as it was opened.
    val opened = remember { listed }
    val start = opened.ingredient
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
    // What is swapped keeps the amount that is typed, unless there cannot be that much.
    fun current() = Ingredient(food, amount?.takeIf { it.problem() == null } ?: start.amount)
    HuginSheet(onClose, closer.state) {
        Title(food.name)
        if (opened.isDoubtful) Doubt(stringResource(R.string.describe_doubtful))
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
        if (onSwap != null) {
            TextButton(
                { onSwap(current()) },
                Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            ) {
                Text(stringResource(R.string.describe_swap))
            }
        }
        opened.estimate
            ?.takeIf { opened.isMatched }
            ?.let {
                TextButton(
                    { closer.close { onChange(estimateAgain(current(), it)) } },
                    Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                ) {
                    Text(stringResource(R.string.describe_use_estimate))
                }
            }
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
