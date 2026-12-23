package de.hugin.app.ui.food

import androidx.annotation.StringRes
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
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.asInput
import de.hugin.app.ui.components.DecimalField
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Food
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodDraft
import de.hugin.bridge.FoodPrefill
import de.hugin.bridge.FoodValues
import java.io.Serializable
import kotlinx.coroutines.launch

/** What the form of a barcode starts with: what Open Food Facts knows. Null is unknown. */
data class ProductStart(
    val code: String,
    val name: String? = null,
    val base: FoodBase = FoodBase.GRAM,
    val kcal: Double? = null,
    val protein: Double? = null,
    val carbs: Double? = null,
    val fat: Double? = null,
    val fibre: Double? = null,
    val sugar: Double? = null,
    val salt: Double? = null,
) : Serializable {
    constructor(
        code: String,
        prefill: FoodPrefill,
    ) : this(
        code,
        prefill.name,
        prefill.base,
        prefill.kcal,
        prefill.protein,
        prefill.carbs,
        prefill.fat,
        prefill.fibre,
        prefill.sugar,
        prefill.salt,
    )
}

/**
 * Creates an own food, that of a barcode with a [start]. With an [id] it changes or deletes that
 * own food, or corrects that product.
 */
@Composable
fun FoodFormScreen(
    core: Core,
    id: String?,
    start: ProductStart?,
    onBack: () -> Unit,
    onSaved: (id: String) -> Unit,
) {
    val sheet =
        if (id == null) null else (core.query(id) { it.foodSheet(id) } ?: return).value ?: return
    Form(core, sheet?.food, start, sheet?.portions.orEmpty().isNotEmpty(), onBack, onSaved)
}

/** [food] is null for a new one. */
@Composable
private fun Form(
    core: Core,
    food: Food?,
    start: ProductStart?,
    hasPortions: Boolean,
    onBack: () -> Unit,
    onSaved: (id: String) -> Unit,
) {
    val values = food?.values
    var name by rememberSaveable { mutableStateOf((food?.name ?: start?.name).orEmpty()) }
    var base by rememberSaveable { mutableStateOf(food?.base ?: start?.base ?: FoodBase.GRAM) }
    var kcal by rememberSaveable { mutableStateOf((values?.kcal ?: start?.kcal).input()) }
    var protein by rememberSaveable { mutableStateOf((values?.protein ?: start?.protein).input()) }
    var carbs by rememberSaveable { mutableStateOf((values?.carbs ?: start?.carbs).input()) }
    var fat by rememberSaveable { mutableStateOf((values?.fat ?: start?.fat).input()) }
    var fibre by rememberSaveable { mutableStateOf((values?.fibre ?: start?.fibre).input()) }
    var sugar by rememberSaveable { mutableStateOf((values?.sugar ?: start?.sugar).input()) }
    var salt by rememberSaveable { mutableStateOf((values?.salt ?: start?.salt).input()) }

    var missesValues by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var saving by remember { mutableStateOf(false) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    fun edited() {
        missesValues = false
        error = null
    }
    fun save() {
        if (saving) return
        val draft =
            FoodDraft(
                name,
                base,
                FoodValues(
                    kcal = kcal.toDoubleOrNull() ?: return run { missesValues = true },
                    protein = protein.toDoubleOrNull() ?: return run { missesValues = true },
                    carbs = carbs.toDoubleOrNull() ?: return run { missesValues = true },
                    fat = fat.toDoubleOrNull() ?: return run { missesValues = true },
                    fibre = fibre.toDoubleOrNull(),
                    sugar = sugar.toDoubleOrNull(),
                    salt = salt.toDoubleOrNull(),
                ),
            )
        saving = true
        scope.launch {
            try {
                val id = core.write { hugin ->
                    when {
                        food == null -> hugin.createFood(draft, start?.code)
                        else -> {
                            if (food.isProduct) hugin.correctProduct(food.id, draft)
                            else hugin.updateFood(food.id, draft)
                            food.id
                        }
                    }
                }
                onSaved(id)
            } catch (e: BridgeException) {
                error = e
                saving = false
            }
        }
    }

    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { if (name.isEmpty()) focus.requestFocus() }
    Scaffold { padding ->
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding)
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(
                stringResource(
                    when {
                        food == null -> R.string.food_own_new
                        food.isProduct -> R.string.product_correct
                        else -> R.string.food_own_edit
                    }
                ),
                onBack,
            )
            if (start != null) Caption(stringResource(R.string.barcode_form, start.code))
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
                Label(stringResource(R.string.food_values_for))
                PillPicker(
                    FoodBase.entries,
                    base,
                    label = { stringResource(it.label) },
                    onPick = {
                        base = it
                        edited()
                    },
                )
                if (hasPortions && base != food?.base) {
                    Caption(stringResource(R.string.food_base_changed))
                }
            }
            HuginCard {
                ValueField(kcal, R.string.food_calories, R.string.food_kcal_unit, missesValues) {
                    kcal = it
                    edited()
                }
                ValueField(protein, R.string.food_protein, isRequired = missesValues) {
                    protein = it
                    edited()
                }
                ValueField(carbs, R.string.food_carbs, isRequired = missesValues) {
                    carbs = it
                    edited()
                }
                ValueField(fat, R.string.food_fat, isRequired = missesValues) {
                    fat = it
                    edited()
                }
            }
            HuginCard {
                Label(stringResource(R.string.food_optional))
                ValueField(fibre, R.string.food_fibre) {
                    fibre = it
                    edited()
                }
                ValueField(sugar, R.string.food_sugar) {
                    sugar = it
                    edited()
                }
                ValueField(salt, R.string.food_salt, imeAction = ImeAction.Done) {
                    salt = it
                    edited()
                }
            }
            if (food?.isProduct == true) Caption(stringResource(R.string.product_correct_about))
            if (food != null) Caption(stringResource(R.string.food_past_days_stay))
            val problem =
                if (missesValues) stringResource(R.string.food_values_missing) else error?.text()
            problem?.let {
                Text(
                    it,
                    Modifier.padding(horizontal = Space.tight),
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                if (food?.isOwn == true) DeleteButton { deleting = true }
                Button(::save, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                    Text(stringResource(R.string.save))
                }
            }
        }
    }
    if (deleting && food != null) {
        DeleteDialog(
            stringResource(R.string.food_own_delete_question, food.name),
            onDelete = {
                core.send { it.deleteFood(food.id) }
                onBack()
            },
            onClose = { deleting = false },
        )
    }
}

private fun Double?.input() = this?.asInput().orEmpty()

/** Marked while it is empty but [isRequired]. */
@Composable
private fun ValueField(
    text: String,
    @StringRes label: Int,
    @StringRes unit: Int = R.string.food_unit_g,
    isRequired: Boolean = false,
    imeAction: ImeAction = ImeAction.Next,
    onChange: (String) -> Unit,
) {
    DecimalField(
        text,
        stringResource(label),
        stringResource(unit),
        onChange,
        Modifier.fillMaxWidth(),
        isError = isRequired && text.toDoubleOrNull() == null,
        imeAction = imeAction,
    )
}

@Composable
private fun Label(text: String) {
    Text(text, color = Palette.muted, style = MaterialTheme.typography.bodyMedium)
}

@Composable
private fun Caption(text: String) {
    Text(
        text,
        Modifier.padding(horizontal = Space.tight),
        color = Palette.muted,
        style = MaterialTheme.typography.bodySmall,
    )
}
