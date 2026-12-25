package de.hugin.app.ui.food

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.LoggedName
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.QuietButton
import de.hugin.app.ui.components.rememberSheetCloser
import de.hugin.app.ui.plan.SheetTitle
import de.hugin.bridge.FoodPlace
import de.hugin.bridge.PlateFirst
import de.hugin.bridge.PlateView
import de.hugin.bridge.dayAt
import java.time.LocalDateTime

/**
 * While the plate waits for the meal [on], and [name] is to go on it [to] another one, asks what
 * happens first. Closing it in another way changes nothing.
 */
@Composable
fun PlateQuestionSheet(
    core: Core,
    on: FoodPlace?,
    to: FoodPlace,
    name: LoggedName?,
    now: LocalDateTime,
    onAnswer: (PlateFirst) -> Unit,
    onClose: () -> Unit,
) {
    // A sheet gets Back itself only once its window is up.
    BackHandler(on != null, onClose)
    if (on != null && name != null) Question(core, on, to, name, now, onAnswer, onClose)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Question(
    core: Core,
    on: FoodPlace,
    to: FoodPlace,
    name: LoggedName,
    now: LocalDateTime,
    onAnswer: (PlateFirst) -> Unit,
    onClose: () -> Unit,
) {
    val today = dayAt(now)
    val loaded = core.query(now) { it.plateView(today, now) }?.value
    // The sheet closes with the plate it asked about.
    var plate by remember { mutableStateOf<PlateView?>(null) }
    if (plate == null) plate = loaded
    val closer = rememberSheetCloser(onClose)
    val waiting = on.text(today)
    val target = to.text(today)
    HuginSheet(onClose, closer.state) {
        Column {
            SheetTitle(stringResource(R.string.plate_waits, waiting))
            plate?.let { About(it.about()) }
        }
        MainButton(
            stringResource(R.string.plate_log_it, waiting),
            { closer.close { onAnswer(PlateFirst.LOG) } },
        )
        QuietButton(
            stringResource(R.string.plate_move_it, target),
            { closer.close { onAnswer(PlateFirst.MOVE) } },
            Modifier.fillMaxWidth(),
        )
        About(stringResource(R.string.plate_then_added, name.text(), target))
    }
}

/** Skyr, 250 g, or the names of several foods. */
@Composable
fun LoggedName.text(): String =
    when (this) {
        is LoggedName.Food -> LocalResources.current.nameAndAmount(id, name, base, amount)
        is LoggedName.Foods -> names.text()
    }
