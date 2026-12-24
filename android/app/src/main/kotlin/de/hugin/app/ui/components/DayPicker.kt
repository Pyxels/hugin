package de.hugin.app.ui.components

import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset

/** Picks a day up to the [last], or any without one. The Material picker counts in UTC days. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DayPicker(
    day: LocalDate,
    last: LocalDate?,
    onPick: (LocalDate) -> Unit,
    onClose: () -> Unit,
) {
    val selectable =
        remember(last) { if (last == null) DatePickerDefaults.AllDates else UpTo(last) }
    val state =
        rememberDatePickerState(
            initialSelectedDateMillis = day.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli(),
            selectableDates = selectable,
        )
    DatePickerDialog(
        onClose,
        confirmButton = {
            TextButton({
                state.selectedDateMillis?.let {
                    onPick(utcDay(it))
                }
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

@OptIn(ExperimentalMaterial3Api::class)
private class UpTo(private val last: LocalDate) : SelectableDates {
    override fun isSelectableDate(utcTimeMillis: Long) = !utcDay(utcTimeMillis).isAfter(last)

    override fun isSelectableYear(year: Int) = year <= last.year
}

private fun utcDay(millis: Long): LocalDate =
    Instant.ofEpochMilli(millis).atZone(ZoneOffset.UTC).toLocalDate()
