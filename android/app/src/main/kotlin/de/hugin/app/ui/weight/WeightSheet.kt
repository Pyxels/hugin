package de.hugin.app.ui.weight

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.StepButton
import de.hugin.app.ui.oneDecimal
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Hugin
import de.hugin.bridge.WeightForm
import de.hugin.bridge.stepWeight
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import kotlinx.coroutines.launch

/** Up to three digits and one decimal, while typing. */
private val WeightInput = Regex("""\d{0,3}(\.\d?)?""")

/**
 * Logs, changes or deletes the weight of a day, [initialDay] at first. Picking another day keeps a
 * number that is already typed.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WeightSheet(core: Core, initialDay: LocalDate, today: LocalDate, onClose: () -> Unit) {
    var day by rememberSaveable { mutableStateOf(initialDay) }
    var input by
        rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue()) }
    var typed by rememberSaveable { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var pickingDay by rememberSaveable { mutableStateOf(false) }

    var deleting by rememberSaveable { mutableStateOf(false) }
    var writing by remember { mutableStateOf(false) }

    val loaded = core.query(day) { it.weightForm(day) }?.value
    var form by remember { mutableStateOf<WeightForm?>(null) }
    LaunchedEffect(loaded, writing) {
        // The sheet closes as it was: what a write changed never shows in it.
        if (loaded == null || writing) return@LaunchedEffect
        form = loaded
        if (typed) return@LaunchedEffect
        input = selected(loaded.kg)
    }

    val sheet =
        rememberBottomSheetState(
            initialValue = SheetValue.Hidden,
            enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded),
        )
    val scope = rememberCoroutineScope()
    fun writeAndClose(call: (Hugin) -> Unit) {
        if (writing) return
        writing = true
        scope.launch {
            try {
                core.write(call)
            } catch (e: BridgeException) {
                error = e
                writing = false
                return@launch
            }
            // A drag can interrupt the animation; the sheet closes all the same.
            try {
                sheet.hide()
            } finally {
                onClose()
            }
        }
    }
    val kg = input.text.toDoubleOrNull()
    fun save() {
        if (kg != null) writeAndClose { it.saveWeight(day, kg, today) }
    }

    fun step(up: Boolean) {
        if (writing) return
        val next = input.text.toDoubleOrNull()?.let { stepWeight(it, up) } ?: return
        input = selected(next)
        typed = true
        error = null
    }

    ModalBottomSheet(onClose, sheetState = sheet) {
        Column(
            Modifier.fillMaxWidth()
                .padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    stringResource(R.string.weight_log),
                    style = MaterialTheme.typography.titleLarge,
                )
                TextButton({ pickingDay = true }) { Text(day.withWeekday()) }
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                StepButton(
                    R.drawable.ic_minus,
                    stringResource(R.string.weight_less),
                    enabled = kg != null && stepWeight(kg, false) != null,
                    onStep = { step(up = false) },
                )
                WeightField(
                    input,
                    isError = error != null,
                    onChange = {
                        typed = typed || it.text != input.text
                        input = it
                        error = null
                    },
                    onDone = ::save,
                    Modifier.weight(1f),
                )
                StepButton(
                    R.drawable.ic_plus,
                    stringResource(R.string.weight_more),
                    enabled = kg != null && stepWeight(kg, true) != null,
                    onStep = { step(up = true) },
                )
            }
            error?.let {
                Text(
                    it.text(),
                    Modifier.fillMaxWidth(),
                    color = MaterialTheme.colorScheme.error,
                    textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            Button(
                ::save,
                Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                enabled = kg != null,
            ) {
                Text(stringResource(R.string.weight_save))
            }
            if (form?.logged == true) {
                TextButton(
                    { deleting = true },
                    Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                ) {
                    Text(stringResource(R.string.delete))
                }
            }
        }
    }
    val savedKg = form?.takeIf { it.logged }?.kg
    if (deleting && savedKg != null) {
        DeleteDialog(
            stringResource(R.string.weight_delete_question, savedKg, day.withWeekday()),
            onDelete = { writeAndClose { it.deleteWeight(day) } },
            onClose = { deleting = false },
        )
    }
    if (pickingDay) {
        DayPicker(day, today, onPick = { day = it }, onClose = { pickingDay = false })
    }
}

/** The number to start from, selected, so that typing replaces it. */
private fun selected(kg: Double?): TextFieldValue {
    val text = kg?.oneDecimal().orEmpty()
    return TextFieldValue(text, TextRange(0, text.length))
}

@Composable
private fun WeightField(
    input: TextFieldValue,
    isError: Boolean,
    onChange: (TextFieldValue) -> Unit,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() }
    OutlinedTextField(
        input,
        {
            val next = it.copy(text = it.text.replace(',', '.'))
            if (WeightInput.matches(next.text)) onChange(next)
        },
        modifier.focusRequester(focus),
        textStyle = MaterialTheme.typography.displaySmall.copy(textAlign = TextAlign.Center),
        suffix = {
            Text(
                stringResource(R.string.weight_unit),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyLarge,
            )
        },
        isError = isError,
        singleLine = true,
        keyboardOptions =
            KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions { onDone() },
        shape = MaterialTheme.shapes.small,
    )
}

@Composable
private fun BridgeException.text(): String =
    when (this) {
        is BridgeException.WeightOutOfRange -> stringResource(R.string.weight_out_of_range)
        is BridgeException.FutureDay -> stringResource(R.string.weight_future_day)
        is BridgeException.Store -> stringResource(R.string.weight_failed, v1)
    }

/** The Material picker counts in UTC days. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DayPicker(
    day: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
    onClose: () -> Unit,
) {
    val upToToday =
        remember(today) {
            object : SelectableDates {
                override fun isSelectableDate(utcTimeMillis: Long) =
                    !utcDay(utcTimeMillis).isAfter(today)

                override fun isSelectableYear(year: Int) = year <= today.year
            }
        }
    val state =
        rememberDatePickerState(
            initialSelectedDateMillis = day.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli(),
            selectableDates = upToToday,
        )
    DatePickerDialog(
        onClose,
        confirmButton = {
            TextButton({
                state.selectedDateMillis?.let { onPick(utcDay(it)) }
                onClose()
            }) {
                Text(stringResource(R.string.ok))
            }
        },
        dismissButton = { TextButton(onClose) { Text(stringResource(R.string.cancel)) } },
    ) {
        DatePicker(state)
    }
}

private fun utcDay(millis: Long): LocalDate =
    Instant.ofEpochMilli(millis).atZone(ZoneOffset.UTC).toLocalDate()
