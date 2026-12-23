package de.hugin.app.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.bridge.BridgeException

/** Why a write was refused, in the words of the form that shows it. */
@Composable
fun BridgeException.text(): String =
    when (this) {
        is BridgeException.WeightOutOfRange -> stringResource(R.string.weight_out_of_range)
        is BridgeException.FutureDay -> stringResource(R.string.future_day)
        is BridgeException.HabitNameMissing -> stringResource(R.string.habit_name_missing)
        is BridgeException.HabitUnitMissing -> stringResource(R.string.habit_unit_missing)
        is BridgeException.HabitNoWeekday -> stringResource(R.string.habit_no_weekday)
        is BridgeException.HabitNumberOutOfRange ->
            stringResource(R.string.habit_out_of_range, low.toInt(), high.toInt())
        is BridgeException.Store -> stringResource(R.string.write_failed, v1)
    }
