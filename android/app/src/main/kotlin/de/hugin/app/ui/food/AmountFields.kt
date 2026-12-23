package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SheetState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.asInput
import de.hugin.app.ui.components.BigNumberField
import de.hugin.app.ui.components.DecimalInput
import de.hugin.app.ui.components.PillFlow
import de.hugin.app.ui.components.selected
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.ChartMark
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Food
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.amountValues
import de.hugin.bridge.checkAmount

/** An amount while it is typed. Until it is changed it stays the [start], not rounded as shown. */
class AmountInput
private constructor(private var start: FoodAmount, text: String, portion: FoodPortion?) {
    constructor(amount: FoodAmount) : this(amount, amount.quantity.asInput(), amount.portion)

    var typed by mutableStateOf(selected(text))
    var portion by mutableStateOf(portion)
        private set

    /** Null while the field holds no number. */
    val amount: FoodAmount?
        get() {
            val isStart = typed.text == start.quantity.asInput() && portion == start.portion
            return if (isStart) start
            else typed.text.toDoubleOrNull()?.let { FoodAmount(it, portion) }
        }

    /** Starts again from [amount], selected, so that typing replaces it. */
    fun set(amount: FoodAmount) {
        start = amount
        typed = selected(amount.quantity.asInput())
        portion = amount.portion
    }

    companion object {
        val Saver =
            listSaver<AmountInput, Any?>(
                save = {
                    val start = it.start
                    listOf(
                        start.quantity,
                        start.portion?.name,
                        start.portion?.size,
                        it.typed.text,
                        it.portion?.name,
                        it.portion?.size,
                    )
                },
                restore = { saved ->
                    val start = FoodAmount(saved[0] as Double, portion(saved[1], saved[2]))
                    AmountInput(start, saved[3] as String, portion(saved[4], saved[5]))
                },
            )

        private fun portion(name: Any?, size: Any?): FoodPortion? = name?.let {
            FoodPortion(it as String, size as Double)
        }
    }
}

@Composable
fun rememberAmountInput(amount: FoodAmount): AmountInput =
    rememberSaveable(saver = AmountInput.Saver) { AmountInput(amount) }

/** Why nothing can be done with the amount, or null. */
fun FoodAmount.problem(): BridgeException? =
    try {
        checkAmount(this)
        null
    } catch (e: BridgeException) {
        e
    }

/**
 * The number, the unit it counts, one of [portions] or that of [food], and what the amount holds.
 * [more] actions come after the units.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AmountFields(
    sheet: SheetState,
    food: Food,
    input: AmountInput,
    portions: List<FoodPortion>,
    error: BridgeException?,
    onChange: () -> Unit,
    onUnit: (FoodPortion?) -> Unit,
    onDone: () -> Unit,
    more: @Composable () -> Unit = {},
) {
    val resources = LocalResources.current
    val unit = stringResource(food.base.unit)
    BigNumberField(
        sheet,
        input.typed,
        DecimalInput,
        input.portion?.name ?: unit,
        isError = error != null,
        onChange = {
            if (it.text != input.typed.text) onChange()
            input.typed = it
        },
        onDone = onDone,
        Modifier.fillMaxWidth(),
    )
    error?.let {
        Text(
            it.text(),
            Modifier.fillMaxWidth(),
            color = MaterialTheme.colorScheme.error,
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.bodySmall,
        )
    }
    PillFlow(
        listOf(null) + portions,
        input.portion,
        label = { it?.let { portion -> resources.portion(food, portion) } ?: unit },
        onPick = onUnit,
        more = more,
    )
    // Nothing typed counts as nothing eaten.
    val amount = input.amount ?: FoodAmount(0.0, null)
    val eaten = remember(food, amount) { amountValues(food, amount) }
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            stringResource(R.string.food_kcal, eaten.values.kcal),
            style = MaterialTheme.typography.headlineSmall,
        )
    }
    MacroBar(eaten.shares, height = ChartMark.barLarge)
    MacroGrams(eaten.values.protein, eaten.values.carbs, eaten.values.fat)
}
