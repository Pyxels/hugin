package de.hugin.app.ui.weight

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Button
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.SheetState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.BigNumberField
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.StepButton
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.components.selected
import de.hugin.app.ui.oneDecimal
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.BridgeException
import de.hugin.bridge.WeightForm
import de.hugin.bridge.stepWeight
import java.io.Serializable
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset

/** Up to three digits and one decimal, while typing. */
private val WeightInput = Regex("""\d{0,3}(\.\d?)?""")

/** What the weight sheet opens with: a [day] to log, or the entry of that day to change or move. */
data class WeightOnDay(val day: LocalDate, val isEntry: Boolean) : Serializable

/**
 * Logs, changes or deletes the weight of a day. Picking another day keeps a number that is already
 * typed, and moves the entry the sheet was [opened] with.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WeightSheet(core: Core, opened: WeightOnDay, today: LocalDate, onClose: () -> Unit) {
    var day by rememberSaveable { mutableStateOf(opened.day) }
    val entryDay = if (opened.isEntry) opened.day else day
    var input by
        rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue()) }
    var typed by rememberSaveable { mutableStateOf(false) }
    val writer = rememberSheetWriter(core, onClose)
    var pickingDay by rememberSaveable { mutableStateOf(false) }

    var deleting by rememberSaveable { mutableStateOf(false) }

    val loaded = core.query(entryDay) { it.weightForm(entryDay) }?.value
    var form by remember { mutableStateOf<WeightForm?>(null) }
    LaunchedEffect(loaded, writer.isWriting) {
        // The sheet closes as it was: what a write changed never shows in it.
        if (loaded == null || writer.isWriting) return@LaunchedEffect
        form = loaded
        if (typed) return@LaunchedEffect
        input = loaded.input()
    }

    val kg = input.text.toDoubleOrNull()
    fun save(replaces: Boolean = false) {
        if (kg == null) return
        writer.writeAndClose {
            if (opened.isEntry) it.changeWeight(opened.day, day, kg, replaces, today)
            else it.saveWeight(day, kg, today)
        }
    }
    val taken = writer.error as? BridgeException.WeightDayTaken

    HuginSheet(onClose, writer.state) {
        FlowRow(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                stringResource(
                    if (form?.logged == true) R.string.weight_edit else R.string.weight_log
                ),
                style = MaterialTheme.typography.titleLarge,
            )
            TextButton({ pickingDay = true }) { Text(day.withWeekday()) }
        }
        WeightField(
            writer.state,
            input,
            isError = writer.error != null && taken == null,
            onChange = {
                if (writer.isWriting) return@WeightField
                typed = typed || it.text != input.text
                input = it
                writer.error = null
            },
            onDone = { save() },
        )
        writer.error
            ?.takeIf { taken == null }
            ?.let {
                ErrorText(it.text(), Modifier.fillMaxWidth(), TextAlign.Center)
            }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            if (form?.logged == true) DeleteButton { deleting = true }
            Button(
                { save() },
                Modifier.weight(1f).heightIn(min = Space.touchTarget),
                enabled = kg != null,
            ) {
                Text(stringResource(R.string.save))
            }
        }
    }
    val savedKg = form?.takeIf { it.logged }?.kg
    if (deleting && savedKg != null) {
        DeleteDialog(
            stringResource(R.string.weight_delete_question, savedKg, entryDay.withWeekday()),
            onDelete = { writer.writeAndClose { it.deleteWeight(entryDay) } },
            onClose = { deleting = false },
        )
    }
    if (taken != null) {
        DeleteDialog(
            taken.text(),
            onDelete = { save(replaces = true) },
            onClose = { writer.error = null },
            action = stringResource(R.string.weight_replace),
        )
    }
    if (pickingDay) {
        DayPicker(day, today, onPick = { day = it }, onClose = { pickingDay = false })
    }
}

/** The weight to type or to step, large and with the keyboard open. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WeightField(
    sheet: SheetState,
    input: TextFieldValue,
    isError: Boolean,
    onChange: (TextFieldValue) -> Unit,
    onDone: () -> Unit,
) {
    fun next(up: Boolean) = input.text.toDoubleOrNull()?.let { stepWeight(it, up) }
    fun step(up: Boolean) {
        next(up)?.let { onChange(selected(it.oneDecimal())) }
    }
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StepButton(
            R.drawable.ic_minus,
            stringResource(R.string.weight_less),
            enabled = next(up = false) != null,
            onStep = { step(up = false) },
        )
        BigNumberField(
            sheet,
            input,
            WeightInput,
            stringResource(R.string.weight_unit),
            isError,
            onChange,
            onDone,
            Modifier.weight(1f),
        )
        StepButton(
            R.drawable.ic_plus,
            stringResource(R.string.weight_more),
            enabled = next(up = true) != null,
            onStep = { step(up = true) },
        )
    }
}

fun WeightForm.input() = selected(kg?.oneDecimal().orEmpty())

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
