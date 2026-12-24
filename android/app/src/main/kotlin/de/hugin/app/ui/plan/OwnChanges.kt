package de.hugin.app.ui.plan

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.SheetWriter
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Hugin
import de.hugin.bridge.PlanOwnChanges
import de.hugin.bridge.PlanSaved
import java.io.Serializable
import java.time.LocalDate
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/** Of the [weeks] a change would fill, [own] have workouts the user changed. */
data class OwnChangesQuestion(val weeks: Int, val own: Int) : Serializable

/** What has to be asked before anything is written, or null when it is. */
fun PlanSaved.question(): OwnChangesQuestion? =
    when (this) {
        is PlanSaved.Done -> null
        is PlanSaved.Asks -> OwnChangesQuestion(weeks.toInt(), own.toInt())
    }

/** Writes and closes the sheet, or keeps it open with its input for a question. */
fun SheetWriter.writeAsking(onAsk: (OwnChangesQuestion) -> Unit, call: (Hugin) -> PlanSaved) =
    write(call) { saved ->
        val question = saved.question()
        question?.let(onAsk)
        question == null
    }

/** Asks what filling does with own changes. Without an answer nothing is written. */
@Composable
fun OwnChangesDialog(
    question: OwnChangesQuestion,
    onAnswer: (PlanOwnChanges) -> Unit,
    onClose: () -> Unit,
) {
    // The second of a double tap on what led here must not answer.
    var isSettled by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        delay(SETTLE_MILLIS)
        isSettled = true
    }
    val answer = { answer: PlanOwnChanges -> if (isSettled) onAnswer(answer) }
    val close = { if (isSettled) onClose() }
    AlertDialog(
        onDismissRequest = close,
        confirmButton = {
            TextButton({ answer(PlanOwnChanges.KEEP) }) {
                Text(stringResource(R.string.plan_own_keep))
            }
        },
        dismissButton = {
            TextButton({ answer(PlanOwnChanges.REPLACE) }) {
                Text(stringResource(R.string.plan_own_replace))
            }
            // Laid out from the end: it stands first.
            TextButton(close) { Text(stringResource(R.string.cancel)) }
        },
        title = { Text(stringResource(R.string.plan_own_title)) },
        text = {
            Text(
                pluralStringResource(
                    R.plurals.plan_own_question,
                    question.weeks,
                    question.weeks,
                    question.own,
                ),
                style = MaterialTheme.typography.bodyLarge,
            )
        },
    )
}

/** Fills the week of [day] anew from [typicalWeek], after a confirmation. */
@Composable
fun RefillDialog(core: Core, day: LocalDate, typicalWeek: String, onClose: () -> Unit) {
    var question by rememberSaveable { mutableStateOf<OwnChangesQuestion?>(null) }
    var isWriting by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    // The dialog stays until it is done, for the scope ends with it.
    fun refill(answer: PlanOwnChanges?) {
        if (isWriting) return
        isWriting = true
        scope.launch {
            try {
                val saved = core.write { it.refillPlanWeek(day, LocalDate.now(), answer) }
                ensureActive()
                question = saved.question()
                if (question == null) onClose()
            } catch (e: BridgeException) {
                ensureActive()
                core.fail(e)
                onClose()
            }
            isWriting = false
        }
    }
    // The answer may still be a question.
    val close = { if (!isWriting) onClose() }
    val asked = question
    if (asked != null) {
        OwnChangesDialog(asked, onAnswer = ::refill, close)
        return
    }
    AlertDialog(
        onDismissRequest = close,
        confirmButton = {
            TextButton({ refill(answer = null) }) { Text(stringResource(R.string.plan_refill)) }
        },
        dismissButton = { TextButton(close) { Text(stringResource(R.string.cancel)) } },
        text = {
            Text(
                stringResource(R.string.plan_refill_question, typicalWeek),
                style = MaterialTheme.typography.bodyLarge,
            )
        },
    )
}
