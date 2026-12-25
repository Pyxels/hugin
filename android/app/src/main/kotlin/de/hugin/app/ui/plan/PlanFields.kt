package de.hugin.app.ui.plan

import androidx.annotation.StringRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.Segments
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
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
    canSave: Boolean = true,
) {
    Column(
        Modifier.padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        error?.let { ErrorText(it.text(), Modifier.fillMaxWidth(), TextAlign.Center) }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            onDelete?.let { DeleteButton(stringResource(delete), it) }
            Button(
                onSave,
                Modifier.weight(1f).heightIn(min = Space.touchTarget),
                enabled = canSave,
            ) {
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
    lines: Int = 1,
    onChange: (String) -> Unit,
) {
    OutlinedTextField(
        text,
        onChange,
        Modifier.fillMaxWidth(),
        label = { Text(stringResource(label)) },
        isError = isError,
        singleLine = !isLong,
        minLines = lines,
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

private const val KINDS_IN_ROW = 3
private const val KINDS_IN_NARROW_ROW = 2

/** What sport, beside each other in rows, or below each other for a large font. */
@Composable
fun KindChips(
    kinds: List<PlanWorkoutKind>,
    selected: PlanWorkoutKind,
    onPick: (PlanWorkoutKind) -> Unit,
) {
    val inRow =
        when {
            isLargeFont() -> 1
            areColumnsNarrow() -> KINDS_IN_NARROW_ROW
            else -> KINDS_IN_ROW
        }
    Column(
        Modifier.selectableGroup(),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        kinds.chunked(inRow).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(Space.tight)) {
                row.forEach { Chip(it, it == selected, Modifier.weight(1f)) { onPick(it) } }
                repeat(inRow - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun Chip(
    kind: PlanWorkoutKind,
    isSelected: Boolean,
    modifier: Modifier,
    onPick: () -> Unit,
) {
    val color = if (isSelected) Palette.onAccent else Palette.text
    Row(
        modifier
            .heightIn(min = Space.touchTarget)
            .clip(CircleShape)
            .background(if (isSelected) Palette.accent else Palette.ground)
            .selectable(isSelected, role = Role.RadioButton, onClick = onPick)
            .padding(horizontal = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.tight, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(kind.icon),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = color,
        )
        Text(
            stringResource(kind.label),
            color = color,
            maxLines = 1,
            softWrap = false,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

/** The kinds to choose from. A rest is only there for one that is one. */
fun kindsFor(kind: PlanWorkoutKind): List<PlanWorkoutKind> =
    RaceSports +
        PlanWorkoutKind.STRENGTH +
        PlanWorkoutKind.OTHER +
        listOfNotNull(kind.takeIf { it == PlanWorkoutKind.REST })

/**
 * The fields of a workout, with its [day] below its effort and [more] after its numbers. The
 * [start] is what it was opened as.
 */
@Composable
fun WorkoutInputs(
    input: WorkoutInput,
    start: PlanWorkoutKind,
    error: BridgeException?,
    onEdited: () -> Unit,
    day: @Composable () -> Unit,
    more: @Composable () -> Unit = {},
) {
    KindChips(kindsFor(start), input.kind) {
        input.kind = it
        onEdited()
    }
    val isRest = input.kind == PlanWorkoutKind.REST
    if (!isRest) {
        Segments(
            listOf(false, true),
            input.isHard,
            label = { stringResource(if (it) R.string.plan_hard else R.string.plan_easy) },
            onPick = { input.isHard = it },
            ground = Palette.ground,
        ) {
            // The purple does not show on the accent.
            Box(
                Modifier.background(Palette.surface, RoundedCornerShape(Radius.barEnd))
                    .padding(ChartMark.line)
            ) {
                EffortIcon(it)
            }
        }
    }
    day()
    if (!isRest) {
        input.numbers.forEach { PlanNumberField(it, error, onEdited) }
        more()
    }
    PlanTextField(input.note, R.string.plan_note, isLong = true) { input.note = it }
}

/** Looks like a field with its [label] in it, and opens what the value is picked in. */
@Composable
fun PickField(label: String, text: String, isError: Boolean = false, onClick: () -> Unit) {
    val color = if (isError) Palette.error else Palette.outline
    Surface(
        onClick,
        Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.small,
        color = Palette.surface,
        border = BorderStroke(Space.border, color),
    ) {
        Row(
            Modifier.heightIn(min = Space.addButton)
                .padding(horizontal = Space.screen, vertical = Space.tight),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Caption(label)
                Text(text, style = MaterialTheme.typography.bodyLarge)
            }
            Chevron()
        }
    }
}
