package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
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
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.asInput
import de.hugin.app.ui.components.BigNumberField
import de.hugin.app.ui.components.DecimalInput
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.PillFlow
import de.hugin.app.ui.components.StepButton
import de.hugin.app.ui.components.selected
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.AmountValues
import de.hugin.bridge.BridgeException
import de.hugin.bridge.DayWithAmount
import de.hugin.bridge.Food
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.amountValues
import de.hugin.bridge.checkAmount
import de.hugin.bridge.dayAt
import de.hugin.bridge.startAmount
import de.hugin.bridge.stepAmount
import java.time.LocalDate
import java.time.LocalDateTime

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

/** What an [amount] of a food does to a [day], none without a goal; it can [replace] an entry. */
@Composable
fun Core.dayWithAmount(
    food: Food,
    amount: FoodAmount?,
    day: LocalDate,
    now: LocalDateTime,
    replace: String? = null,
): DayWithAmount? {
    // Nothing typed counts as nothing eaten.
    val eaten = amount ?: Nothing
    return query(food, eaten, day, now, replace) {
            it.amountEffect(food, eaten, replace, day, dayAt(now), now).day
        }
        ?.value
}

private val Nothing = FoodAmount(0.0, null)

/**
 * The number, the unit it counts, one of [portions] or that of [food], and what the amount holds
 * and leaves of the [day]. [more] actions come after the units.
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
    onDone: () -> Unit,
    day: DayWithAmount? = null,
    more: @Composable () -> Unit = {},
) {
    val resources = LocalResources.current
    val amount = input.amount ?: Nothing
    AmountFields(
        sheet,
        food.base,
        input,
        portions,
        label = { resources.portion(food, it) },
        remember(food, amount) { amountValues(food, amount) },
        day,
        error,
        onChange,
        onDone,
        more,
    )
}

/** The same for what has no food, such as a dish on the plate. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AmountFields(
    sheet: SheetState,
    base: FoodBase,
    input: AmountInput,
    units: List<FoodPortion>,
    label: (FoodPortion) -> String,
    eaten: AmountValues,
    day: DayWithAmount?,
    error: BridgeException?,
    onChange: () -> Unit,
    onDone: () -> Unit,
    more: @Composable () -> Unit = {},
) {
    val unit = stringResource(base.unit)
    val start = input.amount ?: FoodAmount(0.0, input.portion)
    val less = stepAmount(base, start, false)
    val greater = stepAmount(base, start, true)
    fun set(amount: FoodAmount) {
        input.set(amount)
        onChange()
    }
    val field =
        @Composable { modifier: Modifier ->
            BigNumberField(
                sheet,
                input.typed,
                DecimalInput,
                input.portion?.name ?: base.unitText(input.typed.text.toDoubleOrNull()),
                isError = error != null,
                onChange = {
                    if (it.text != input.typed.text) onChange()
                    input.typed = it
                },
                onDone = onDone,
                modifier,
            )
        }
    val minus =
        @Composable {
            StepButton(
                R.drawable.ic_minus,
                stringResource(R.string.amount_less),
                enabled = less != null,
                onStep = { less?.let(::set) },
            )
        }
    val plus =
        @Composable {
            StepButton(
                R.drawable.ic_plus,
                stringResource(R.string.amount_more),
                enabled = greater != null,
                onStep = { greater?.let(::set) },
            )
        }
    if (isLargeFont()) {
        field(Modifier.fillMaxWidth())
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            minus()
            plus()
        }
    } else {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            minus()
            field(Modifier.weight(1f))
            plus()
        }
    }
    error?.let { ErrorText(it.text(), Modifier.fillMaxWidth(), TextAlign.Center) }
    PillFlow(
        listOf(null) + units,
        input.portion,
        label = { it?.let(label) ?: unit },
        onPick = { set(startAmount(base, it)) },
        more = more,
    )
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = ApartWithGap,
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            stringResource(R.string.food_kcal, eaten.values.kcal),
            style = MaterialTheme.typography.headlineSmall,
        )
        day?.let { Text(leftText(it.left), style = MaterialTheme.typography.labelLarge) }
    }
    if (day == null) MacroBar(eaten.shares, height = ChartMark.barLarge)
    else TargetBar(day.bar, height = ChartMark.barLarge)
    MacroGrams(eaten.values.protein, eaten.values.carbs, eaten.values.fat)
}
