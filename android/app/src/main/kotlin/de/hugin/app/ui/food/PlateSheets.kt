package de.hugin.app.ui.food

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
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
import androidx.compose.ui.text.input.TextFieldValue
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.LogMessage
import de.hugin.app.LoggedName
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.asInput
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DecimalField
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.components.asFooter
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.components.selected
import de.hugin.app.ui.plan.SheetButtons
import de.hugin.app.ui.plan.SheetTitle
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodBase
import de.hugin.bridge.Hugin
import de.hugin.bridge.PlateDish
import de.hugin.bridge.PlateEntrySheet
import de.hugin.bridge.PlateView
import de.hugin.bridge.dayAt
import java.time.LocalDate
import java.time.LocalDateTime
import kotlinx.coroutines.launch

/** The sheet or dialog of an [edit] in a [PlateCard]. */
@Composable
fun PlateSheets(
    core: Core,
    logger: FoodLogger,
    plate: PlateView?,
    edit: PlateEdit?,
    now: LocalDateTime,
    onClose: () -> Unit,
) {
    // A sheet gets Back itself only once its window is up.
    BackHandler(edit != null, onClose)
    if (edit == null) return
    val today = dayAt(now)
    // What is open closes as it was, also when a write took it off the plate.
    var first by remember(edit) { mutableStateOf<PlateView?>(null) }
    if (first == null) first = plate
    val opened = first
    val dish = edit.dish?.let { id -> opened?.dishes?.find { it.id == id } }
    if (opened == null || edit.dish != null && dish == null) {
        // It went while Android had ended the app.
        LaunchedEffect(edit) { onClose() }
        return
    }
    key(edit) {
        when (edit) {
            PlateEdit.Place -> PlatePlaceSheet(core, opened, today, onClose)
            PlateEdit.Clear ->
                DeleteDialog(
                    stringResource(R.string.plate_clear_question),
                    onDelete = { core.send { it.clearPlate() } },
                    onClose = onClose,
                    action = stringResource(R.string.plate_clear),
                )
            is PlateEdit.Entry -> PlateEntrySheet(core, logger, edit.id, opened.day, now, onClose)
            is PlateEdit.Eat -> dish?.let { EatSheet(core, it, now, onClose) }
            is PlateEdit.Weigh -> dish?.let { WeighDialog(core, it, onClose) }
            is PlateEdit.Rename -> dish?.let { RenameDialog(core, it, onClose) }
        }
    }
}

/** Changes what day and meal the plate is for. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlatePlaceSheet(
    core: Core,
    plate: PlateView,
    today: LocalDate,
    onClose: () -> Unit,
) {
    val from = MealOnDay(plate.place)
    var to by rememberSaveable { mutableStateOf(from) }
    val writer = rememberSheetWriter(core, onClose)
    HuginSheet(
        onClose,
        writer.state,
        footer = {
            TwoButtons(
                stringResource(R.string.cancel),
                onNo = onClose,
                stringResource(R.string.ok),
                onYes = {
                    val place = to.place
                    writer.writeAndClose { it.movePlate(place, today) }
                },
                Modifier.asFooter(),
                canAccept = to != from,
            )
        },
    ) {
        Column {
            SheetTitle(stringResource(R.string.plate_place))
            About(plate.about())
        }
        PlaceFields(to, today) {
            to = it
            writer.error = null
        }
        writer.error?.let { ErrorText(it.text()) }
    }
}

/** Changes the amount of a food on the plate or takes it off. Both can be undone. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlateEntrySheet(
    core: Core,
    logger: FoodLogger,
    id: String,
    day: LocalDate,
    now: LocalDateTime,
    onClose: () -> Unit,
) {
    val loaded = core.query(id) { it.plateEntrySheet(id) }
    // The sheet closes as it was: what a write changed or took off never shows in it.
    var first by remember { mutableStateOf<PlateEntrySheet?>(null) }
    if (first == null) first = loaded?.value
    val entry = first
    if (entry == null) {
        // It went while Android had ended the app.
        if (loaded != null) LaunchedEffect(Unit) { onClose() }
        return
    }
    val food = entry.food
    val input = rememberAmountInput(entry.amount)
    val writer = rememberSheetWriter(core, onClose)
    val amount = input.amount
    fun save() {
        if (amount == null) return
        val name = LoggedName.Food(food.id, food.name, food.base, amount)
        writer.writeAndClose({
            if (amount != entry.amount) logger.offerUndo(LogMessage.Changed(name, entry.amount, id))
        }) {
            it.updatePlateEntry(id, amount)
        }
    }
    HuginSheet(
        onClose,
        writer.state,
        footer = {
            SheetButtons(
                writer.error,
                delete = R.string.ingredient_remove,
                onDelete = {
                    writer.writeAndClose({
                        logger.offerUndo(LogMessage.TakenOff(food.name, id))
                    }) {
                        it.takeOffPlate(listOf(id))
                    }
                },
                onSave = ::save,
                canSave = amount != null,
            )
        },
    ) {
        SheetTitle(food.name)
        AmountFields(
            writer.state,
            food,
            input,
            entry.portions,
            error = null,
            onChange = { writer.error = null },
            onDone = ::save,
            day = core.dayWithAmount(food, amount, day, now, replace = id),
        )
    }
}

/** How much of a dish is eaten now: portions, or grams once the pot has a weight. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun EatSheet(core: Core, dish: PlateDish, now: LocalDateTime, onClose: () -> Unit) {
    val input = rememberAmountInput(dish.eaten)
    val writer = rememberSheetWriter(core, onClose)
    val typed = input.amount
    val amount = typed ?: dish.eaten.copy(quantity = 0.0)
    val effect =
        core
            .query(dish.id, amount, now) {
                try {
                    it.dishEffect(dish.id, amount, dayAt(now), now)
                } catch (_: BridgeException.UnknownFood) {
                    // It just went off the plate.
                    null
                }
            }
            ?.value ?: return
    fun save() {
        if (typed != null) writer.writeAndClose { it.eatDish(dish.id, typed) }
    }
    HuginSheet(onClose, writer.state) {
        Column {
            SheetTitle(dish.name)
            About(stringResource(R.string.dish_eat))
        }
        AmountFields(
            writer.state,
            FoodBase.PORTION,
            input,
            listOfNotNull(dish.gram),
            label = { it.name },
            effect.values,
            effect.day,
            writer.error,
            onChange = { writer.error = null },
            onDone = ::save,
        )
        MainButton(stringResource(R.string.save), ::save, enabled = typed != null)
    }
}

@Composable
private fun WeighDialog(core: Core, dish: PlateDish, onClose: () -> Unit) {
    var weight by rememberSaveable { mutableStateOf(dish.weight?.asInput().orEmpty()) }
    PlateDialog(
        core,
        stringResource(R.string.dish_weight),
        onClose,
        save = { it.weighDish(dish.id, weight.toDoubleOrNull()) },
    ) { focus, onChange, _ ->
        Caption(stringResource(R.string.dish_weight_about))
        DecimalField(
            weight,
            label = null,
            suffix = stringResource(R.string.food_unit_g),
            onChange = {
                weight = it
                onChange()
            },
            focus,
            imeAction = ImeAction.Done,
        )
    }
}

@Composable
private fun RenameDialog(core: Core, dish: PlateDish, onClose: () -> Unit) {
    var name by
        rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(selected(dish.name)) }
    PlateDialog(
        core,
        stringResource(R.string.dish_rename),
        onClose,
        save = { it.renameDish(dish.id, name.text) },
    ) { focus, onChange, onDone ->
        OutlinedTextField(
            name,
            {
                name = it
                onChange()
            },
            focus,
            singleLine = true,
            keyboardOptions =
                KeyboardOptions(
                    capitalization = KeyboardCapitalization.Sentences,
                    imeAction = ImeAction.Done,
                ),
            keyboardActions = KeyboardActions { onDone() },
            shape = MaterialTheme.shapes.small,
        )
    }
}

/** One value of a dish, written with [save]. The [field] takes the focus. */
@Composable
private fun PlateDialog(
    core: Core,
    title: String,
    onClose: () -> Unit,
    save: (Hugin) -> Unit,
    field: @Composable (focus: Modifier, onChange: () -> Unit, onDone: () -> Unit) -> Unit,
) {
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var isSaving by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    fun write() {
        if (isSaving) return
        isSaving = true
        scope.launch {
            try {
                core.write(save)
                onClose()
            } catch (e: BridgeException) {
                error = e
                isSaving = false
            }
        }
    }
    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(title, style = MaterialTheme.typography.titleLarge) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                field(Modifier.fillMaxWidth().focusRequester(focus), { error = null }, ::write)
                error?.let { ErrorText(it.text()) }
            }
        },
        confirmButton = { TextButton(::write) { Text(stringResource(R.string.save)) } },
        dismissButton = { TextButton(onClose) { Text(stringResource(R.string.cancel)) } },
    )
}
