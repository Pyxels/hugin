package de.hugin.app.ui.food

import androidx.activity.compose.LocalActivity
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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import de.hugin.app.Core
import de.hugin.app.LabelReader
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DecimalField
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.ScreenOver
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Food
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.FoodPrefill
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
 * Creates an own food, that of a barcode with a [start], else beginning with a [name]. With an [id]
 * it changes or deletes that own food, or corrects that product. [labels] reads the label on a
 * photo for it.
 */
@Composable
fun FoodFormScreen(
    core: Core,
    labels: LabelReader,
    id: String?,
    start: ProductStart?,
    name: String,
    onBack: () -> Unit,
    onSaved: (id: String) -> Unit,
) {
    val sheet =
        if (id == null) null else (core.query(id) { it.foodSheet(id) } ?: return).value ?: return
    val hasPortions = sheet?.portions.orEmpty().isNotEmpty()
    Form(core, labels, sheet?.food, start, name, hasPortions, onBack, onSaved)
}

/** [food] is null for a new one. */
@Composable
private fun Form(
    core: Core,
    labels: LabelReader,
    food: Food?,
    start: ProductStart?,
    name: String,
    hasPortions: Boolean,
    onBack: () -> Unit,
    onSaved: (id: String) -> Unit,
) {
    val initial = rememberSaveable {
        food?.let { FoodInput(it) } ?: start?.let { FoodInput(it) } ?: FoodInput(name)
    }
    var input by rememberSaveable { mutableStateOf(initial) }
    // What the user has not typed. A label takes no name from a food that has one.
    var untouched by rememberSaveable { mutableStateOf(initial.copy(name = "")) }
    var label by rememberSaveable { mutableStateOf<ReadLabel?>(null) }
    var isHeldBack by rememberSaveable { mutableStateOf(false) }
    // The photo is gone when Android ends the app, so the form has to know that there was one.
    var hasPhoto by rememberSaveable { mutableStateOf(false) }
    var isPhotographing by rememberSaveable { mutableStateOf(false) }

    var missesValues by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var saving by remember { mutableStateOf(false) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    fun edit(new: FoodInput) {
        input = new
        missesValues = false
        error = null
    }
    val activity = LocalActivity.current
    DisposableEffect(labels) {
        onDispose { if (activity?.isChangingConfigurations != true) labels.clear() }
    }
    fun fillWith(label: ReadLabel) {
        edit(input.filledWith(label.input, untouched))
        untouched = label.input
        isHeldBack = false
    }
    fun pick(base: FoodBase) {
        edit(input.copy(base = base))
        // What the user typed is now for the same as the label.
        label?.takeIf { isHeldBack && it.input.base == base }?.let(::fillWith)
    }
    val request = labels.request
    LaunchedEffect(request) {
        if (request == null) return@LaunchedEffect
        hasPhoto = true
        val read = request.label ?: return@LaunchedEffect
        val new = ReadLabel(read)
        label = new
        isHeldBack = input.contradicts(new.input, untouched)
        if (!isHeldBack) fillWith(new)
        hasPhoto = false
        labels.clear()
    }

    val serving = label?.servingName?.takeIf { !isHeldBack && input.base != FoodBase.PORTION }
    fun save() {
        if (saving) return
        val draft = input.draft() ?: return run { missesValues = true }
        val portion = serving?.let { name ->
            input.serving.toDoubleOrNull()?.let { FoodPortion(name, it) }
        }
        // Before anything is written, or a second try would write the food twice.
        val problem = portion?.let { FoodAmount(1.0, it).problem() }
        if (problem != null) return run { error = problem }
        saving = true
        scope.launch {
            try {
                val id = core.write { hugin ->
                    val id =
                        when {
                            food == null -> hugin.createFood(draft, start?.code)
                            else -> {
                                if (food.isProduct) hugin.correctProduct(food.id, draft)
                                else hugin.updateFood(food.id, draft)
                                food.id
                            }
                        }
                    portion?.let { hugin.savePortion(id, it) }
                    id
                }
                onSaved(id)
            } catch (e: BridgeException) {
                error = e
                saving = false
            }
        }
    }

    // A label that is still being read costs too.
    val isReading = request != null && request.error == null
    val back = askingBack(input != initial || isReading, onBack)
    val scroll = rememberScrollState()
    ScreenOver(
        isPhotographing,
        onClose = { isPhotographing = false },
        screen = {
            PhotoScreen(
                stringResource(R.string.label_photograph),
                stringResource(R.string.label_hint),
                onBack = { isPhotographing = false },
                onPhoto = {
                    // It can still be taken when this is left.
                    if (isPhotographing) labels.send(it)
                    isPhotographing = false
                },
            )
        },
    ) {
        val focus = remember { FocusRequester() }
        LaunchedEffect(isPhotographing) {
            // The Back gesture from the camera shows the form before it is there.
            if (isPhotographing) return@LaunchedEffect
            val isNew = label == null && !hasPhoto && labels.request == null
            if (isNew && input.name.isEmpty()) focus.requestFocus()
        }
        Scaffold { padding ->
            Column(
                Modifier.fillMaxSize()
                    .padding(padding)
                    .consumeWindowInsets(padding)
                    .imePadding()
                    .verticalScroll(scroll)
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
                    back,
                )
                if (start != null)
                    Caption(
                        stringResource(R.string.barcode_form, start.code),
                        Modifier.padding(horizontal = Space.tight),
                    )
                LabelCard(
                    labels,
                    LabelStatus(
                        label,
                        isHeldBack,
                        isDoubtful = !isHeldBack && label?.isDoubtful(input) == true,
                        isInterrupted = hasPhoto && request == null,
                    ),
                    input.base,
                    onPhotograph = { isPhotographing = true },
                    onCancel = {
                        hasPhoto = false
                        labels.clear()
                    },
                    onReplace = {
                        label?.let {
                            // The name fits whatever the values are for.
                            val name = input.filledWith(it.input, untouched).name
                            edit(it.input.copy(name = name))
                            untouched = it.input
                            isHeldBack = false
                        }
                    },
                )
                HuginCard {
                    OutlinedTextField(
                        input.name,
                        { edit(input.copy(name = it)) },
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
                        input.base,
                        label = { stringResource(it.label) },
                        onPick = ::pick,
                    )
                    if (hasPortions && input.base != food?.base) {
                        Caption(
                            stringResource(R.string.food_base_changed),
                            Modifier.padding(horizontal = Space.tight),
                        )
                    }
                }
                HuginCard {
                    ValueField(
                        input.kcal,
                        R.string.food_calories,
                        R.string.food_kcal_unit,
                        missesValues,
                    ) {
                        edit(input.copy(kcal = it))
                    }
                    ValueField(input.protein, R.string.food_protein, isRequired = missesValues) {
                        edit(input.copy(protein = it))
                    }
                    ValueField(input.carbs, R.string.food_carbs, isRequired = missesValues) {
                        edit(input.copy(carbs = it))
                    }
                    ValueField(input.fat, R.string.food_fat, isRequired = missesValues) {
                        edit(input.copy(fat = it))
                    }
                }
                HuginCard {
                    Label(stringResource(R.string.food_optional))
                    if (serving != null) {
                        ValueField(input.serving, R.string.label_serving, input.base.unit) {
                            edit(input.copy(serving = it))
                        }
                    }
                    ValueField(input.fibre, R.string.food_fibre) {
                        edit(input.copy(fibre = it))
                    }
                    ValueField(input.sugar, R.string.food_sugar) {
                        edit(input.copy(sugar = it))
                    }
                    ValueField(input.salt, R.string.food_salt, imeAction = ImeAction.Done) {
                        edit(input.copy(salt = it))
                    }
                }
                if (food?.isProduct == true)
                    Caption(
                        stringResource(R.string.product_correct_about),
                        Modifier.padding(horizontal = Space.tight),
                    )
                if (food != null)
                    Caption(
                        stringResource(R.string.food_past_days_stay),
                        Modifier.padding(horizontal = Space.tight),
                    )
                val problem =
                    if (missesValues) stringResource(R.string.food_values_missing)
                    else error?.text()
                LaunchedEffect(problem) {
                    if (problem == null) return@LaunchedEffect
                    // Once the text is laid out: it pushes Save down.
                    withFrameNanos {}
                    scroll.animateScrollTo(scroll.maxValue, Motion.change())
                }
                problem?.let {
                    ErrorText(it, Modifier.padding(horizontal = Space.tight))
                }
                Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                    if (food?.isOwn == true) DeleteButton { deleting = true }
                    Button(::save, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                        Text(stringResource(R.string.save))
                    }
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
