package de.hugin.app.ui.plan

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.PillFlow
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import java.time.LocalDate

@Composable
fun SheetTitle(text: String) {
    Text(
        text,
        Modifier.semantics { heading() },
        style = MaterialTheme.typography.titleLarge,
    )
}

/** What went wrong and the actions, which stay below the fields that scroll. */
@Composable
fun SheetButtons(
    error: BridgeException?,
    @StringRes delete: Int = R.string.delete,
    @StringRes save: Int = R.string.save,
    onDelete: (() -> Unit)?,
    onSave: () -> Unit,
) {
    Column(
        Modifier.padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        error?.let { ErrorText(it.text(), Modifier.fillMaxWidth(), TextAlign.Center) }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            onDelete?.let { DeleteButton(stringResource(delete), it) }
            Button(onSave, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                Text(stringResource(save))
            }
        }
    }
}

@Composable
fun PlanTextField(
    text: String,
    @StringRes label: Int,
    isLong: Boolean,
    isError: Boolean = false,
    onChange: (String) -> Unit,
) {
    OutlinedTextField(
        text,
        onChange,
        Modifier.fillMaxWidth(),
        label = { Text(stringResource(label)) },
        isError = isError,
        singleLine = !isLong,
        keyboardOptions =
            KeyboardOptions(
                KeyboardCapitalization.Sentences,
                imeAction = if (isLong) ImeAction.Default else ImeAction.Done,
            ),
        shape = MaterialTheme.shapes.small,
    )
}

/** The type, the size and the note of a workout while they are changed. */
class WorkoutInput(
    kind: MutableState<PlanWorkoutKind>,
    isHard: MutableState<Boolean>,
    note: MutableState<String>,
    val minutes: PlanNumberInput,
    val distance: PlanNumberInput,
    val climb: PlanNumberInput,
) {
    var kind by kind
    var isHard by isHard
    var note by note

    /** A rest has none. */
    val numbers: List<PlanNumberInput>
        get() = if (kind == PlanWorkoutKind.REST) listOf() else listOf(minutes, distance, climb)

    fun draft(day: LocalDate) =
        PlanWorkoutDraft(
            day = day,
            kind = kind,
            isHard = isHard,
            minutes = minutes.value,
            distance = distance.value,
            climb = climb.value,
            note = note.ifEmpty { null },
        )
}

@Composable
fun rememberWorkoutInput(start: PlanWorkoutDraft): WorkoutInput {
    val kind = rememberSaveable { mutableStateOf(start.kind) }
    val isHard = rememberSaveable { mutableStateOf(start.isHard) }
    val note = rememberSaveable { mutableStateOf(start.note.orEmpty()) }
    val minutes = rememberPlanNumber(PlanNumber.WORKOUT_MINUTES, start.minutes)
    val distance = rememberPlanNumber(PlanNumber.WORKOUT_DISTANCE, start.distance)
    val climb = rememberPlanNumber(PlanNumber.WORKOUT_CLIMB, start.climb)
    return remember { WorkoutInput(kind, isHard, note, minutes, distance, climb) }
}

/** The fields of a workout, with [more] after its numbers. */
@Composable
fun WorkoutInputs(
    input: WorkoutInput,
    error: BridgeException?,
    onEdited: () -> Unit,
    kinds: List<PlanWorkoutKind> = PlanWorkoutKind.entries,
    more: @Composable () -> Unit = {},
) {
    PillFlow(
        kinds,
        input.kind,
        label = { stringResource(it.label) },
        onPick = {
            input.kind = it
            onEdited()
        },
    )
    Column {
        Appearing(input.kind != PlanWorkoutKind.REST) {
            Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                PillPicker(
                    listOf(false, true),
                    input.isHard,
                    label = {
                        stringResource(if (it) R.string.plan_hard else R.string.plan_easy)
                    },
                    onPick = { input.isHard = it },
                )
                listOf(input.minutes, input.distance, input.climb).forEach {
                    PlanNumberField(it, error, onEdited)
                }
                more()
            }
        }
    }
    PlanTextField(input.note, R.string.plan_note, isLong = true) { input.note = it }
}
