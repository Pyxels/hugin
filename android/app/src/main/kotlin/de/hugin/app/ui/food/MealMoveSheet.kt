package de.hugin.app.ui.food

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.LogMessage
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.components.asFooter
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.health.named
import de.hugin.app.ui.plan.SheetTitle
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.MovePreview
import java.io.Serializable
import java.time.LocalDate

/** What moves: all of the meal [from], or only one [entry] of it. [text] says what is in it. */
data class ToMove(
    val from: MealOnDay,
    val entry: MovingFood?,
    val name: String,
    val text: String?,
) : Serializable

/** A food of a meal, and the amount that it gets with the move. */
data class MovingFood(val id: String, val amount: SavedAmount) : Serializable

/** Moves a meal or one of its foods to another day or meal, with what that does to the days. */
@Composable
fun MealMoveSheet(
    core: Core,
    logger: FoodLogger,
    moved: ToMove?,
    today: LocalDate,
    onClose: () -> Unit,
) {
    // A sheet gets Back itself only once its window is up.
    BackHandler(moved != null, onClose)
    if (moved != null)
        key(moved.from.toString(), moved.entry?.id) { Sheet(core, logger, moved, today, onClose) }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Sheet(
    core: Core,
    logger: FoodLogger,
    moved: ToMove,
    today: LocalDate,
    onClose: () -> Unit,
) {
    val from = moved.from
    var to by rememberSaveable { mutableStateOf(from) }
    val writer = rememberSheetWriter(core, onClose)
    // The food moves with the write: the sheet closes with what it said before.
    val loaded =
        core
            .query(moved, to, today) { hugin ->
                if (moved.entry != null || to == from) emptyList()
                else hugin.previewMove(from.place, to.place, today)
            }
            ?.value
    var days by remember { mutableStateOf(emptyList<MovePreview>()) }
    if (loaded != null && !writer.isWriting && !writer.isDone) days = loaded
    fun move() {
        val target = to.place
        writer.writeAndClose({ logger.offerUndo(LogMessage.Moved(it, today)) }) {
            if (moved.entry == null) it.moveMeal(from.place, target, today)
            else it.moveFood(moved.entry.id, moved.entry.amount.amount, target, today)
        }
    }
    HuginSheet(
        onClose,
        writer.state,
        footer = {
            TwoButtons(
                stringResource(R.string.cancel),
                onNo = onClose,
                stringResource(R.string.move),
                onYes = ::move,
                Modifier.asFooter(),
                canAccept = to != from,
            )
        },
    ) {
        Column {
            SheetTitle(stringResource(R.string.move_title, moved.name))
            moved.text?.let { About(it) }
        }
        PlaceFields(to, today) {
            if (!writer.isWriting) {
                to = it
                writer.error = null
            }
        }
        writer.error?.let { ErrorText(it.text()) }
        Column { Appearing(days.takeIf { it.isNotEmpty() }) { Days(it, today) } }
    }
}

@Composable
private fun Days(days: List<MovePreview>, today: LocalDate) {
    Column(
        Modifier.fillMaxWidth()
            .background(Palette.ground, MaterialTheme.shapes.small)
            .padding(horizontal = Space.card, vertical = Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        days.forEach { day ->
            Column(Modifier.semantics(mergeDescendants = true) {}) {
                Text(
                    stringResource(
                        R.string.move_day,
                        day.day.named(today),
                        day.kcalNow,
                        day.kcalThen,
                    ),
                    style = MaterialTheme.typography.bodyMedium,
                )
                day.target?.let { About(stringResource(R.string.food_target, it.toDouble())) }
            }
        }
    }
}
