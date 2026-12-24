package de.hugin.app.ui.plan

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.Loaded
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.AskingSheet
import de.hugin.app.ui.components.DayPicker
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.PillFlow
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.SheetWriter
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanDateDraft
import de.hugin.bridge.PlanDateKind
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanWeekDraft
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.movePlanDate
import java.time.LocalDate

/**
 * What a sheet starts with. It stays while the sheet is open, for the sheet closes as it was. One
 * that is gone closes it.
 */
@Composable
private fun <T : Any> Loaded<T?>?.start(onClose: () -> Unit): T? {
    var start by remember { mutableStateOf<T?>(null) }
    if (start == null) start = this?.value
    val isGone = this != null && start == null
    LaunchedEffect(isGone) { if (isGone) onClose() }
    return start
}

/** The targets, the phase and the marks of the week of [day], or removes it. */
@Composable
fun WeekSheet(core: Core, day: LocalDate, onClose: () -> Unit) {
    val loaded = core.query(day) { (it.planWeek(day).state as? PlanWeekState.InPlan)?.draft }
    WeekFields(core, day, loaded.start(onClose) ?: return, onClose)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WeekFields(core: Core, day: LocalDate, start: PlanWeekDraft, onClose: () -> Unit) {
    val writer = rememberSheetWriter(core, onClose)
    val minutes = rememberPlanNumber(PlanNumber.WEEK_MINUTES, start.minutes)
    val climb = rememberPlanNumber(PlanNumber.WEEK_CLIMB, start.climb)
    val longest = rememberPlanNumber(PlanNumber.WEEK_LONGEST, start.longest)
    var phase by rememberSaveable { mutableStateOf(start.phase.orEmpty()) }
    var note by rememberSaveable { mutableStateOf(start.note.orEmpty()) }
    var isKey by rememberSaveable { mutableStateOf(start.isKey) }
    var isLighter by rememberSaveable { mutableStateOf(start.isLighter) }
    var removing by rememberSaveable { mutableStateOf(false) }
    val draft =
        PlanWeekDraft(
            minutes = minutes.value,
            climb = climb.value,
            longest = longest.value,
            phase = phase.ifEmpty { null },
            note = note.ifEmpty { null },
            isKey = isKey,
            isLighter = isLighter,
            typicalWeek = start.typicalWeek,
        )
    val numbers = listOf(minutes, climb, longest)
    AskingSheet(
        hasInput = (draft != start || numbers.problem() != null) && !writer.isWriting,
        onClose,
        writer.state,
        footer = {
            Buttons(
                writer,
                delete = R.string.plan_week_remove,
                onDelete = { removing = true },
                onSave = {
                    writer.error = numbers.problem()
                    if (writer.error == null)
                        writer.writeAndClose {
                            it.savePlanWeek(day, draft, LocalDate.now(), answer = null)
                        }
                },
            )
        },
    ) {
        SheetTitle(stringResource(R.string.plan_week))
        PlanTextField(phase, R.string.plan_phase, isLong = false) { phase = it }
        numbers.forEach { PlanNumberField(it, writer) }
        SwitchRow(stringResource(R.string.plan_key_week), null, isKey) { isKey = it }
        SwitchRow(stringResource(R.string.plan_lighter_week), null, isLighter) { isLighter = it }
        PlanTextField(note, R.string.plan_note, isLong = true) { note = it }
    }
    if (removing) {
        DeleteDialog(
            stringResource(R.string.plan_week_remove_question),
            onDelete = { writer.writeAndClose { it.deletePlanWeek(day) } },
            onClose = { removing = false },
            action = stringResource(R.string.plan_week_remove),
        )
    }
}

/** Changes, moves or deletes the workout [id], or adds one on [day]. */
@Composable
fun WorkoutSheet(core: Core, id: String?, day: LocalDate, onClose: () -> Unit) {
    val start =
        if (id == null) {
            PlanWorkoutDraft(
                day = day,
                kind = PlanWorkoutKind.RUN,
                isHard = false,
                minutes = null,
                distance = null,
                climb = null,
                note = null,
            )
        } else {
            core.query(id) { it.planWorkout(id) }.start(onClose) ?: return
        }
    WorkoutFields(core, id, start, onClose)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WorkoutFields(
    core: Core,
    id: String?,
    start: PlanWorkoutDraft,
    onClose: () -> Unit,
) {
    val writer = rememberSheetWriter(core, onClose)
    var day by rememberSaveable { mutableStateOf(start.day) }
    var kind by rememberSaveable { mutableStateOf(start.kind) }
    var isHard by rememberSaveable { mutableStateOf(start.isHard) }
    val minutes = rememberPlanNumber(PlanNumber.WORKOUT_MINUTES, start.minutes)
    val distance = rememberPlanNumber(PlanNumber.WORKOUT_DISTANCE, start.distance)
    val climb = rememberPlanNumber(PlanNumber.WORKOUT_CLIMB, start.climb)
    var note by rememberSaveable { mutableStateOf(start.note.orEmpty()) }
    var pickingDay by rememberSaveable { mutableStateOf(false) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val draft =
        PlanWorkoutDraft(
            day = day,
            kind = kind,
            isHard = isHard,
            minutes = minutes.value,
            distance = distance.value,
            climb = climb.value,
            note = note.ifEmpty { null },
        )
    // A rest has none.
    val numbers = if (kind == PlanWorkoutKind.REST) listOf() else listOf(minutes, distance, climb)
    AskingSheet(
        hasInput = (draft != start || numbers.problem() != null) && !writer.isWriting,
        onClose,
        writer.state,
        footer = {
            Buttons(
                writer,
                onDelete = if (id == null) null else ({ deleting = true }),
                onSave = {
                    writer.error = numbers.problem()
                    if (writer.error == null) writer.writeAndClose { it.savePlanWorkout(id, draft) }
                },
            )
        },
    ) {
        FlowRow(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            SheetTitle(
                stringResource(if (id == null) R.string.plan_workout_new else R.string.plan_workout)
            )
            DayButton(day, isError = writer.error is BridgeException.PlanDayOutside) {
                pickingDay = true
            }
        }
        PillFlow(
            PlanWorkoutKind.entries,
            kind,
            label = { stringResource(it.label) },
            onPick = {
                kind = it
                writer.error = null
            },
        )
        Column {
            Appearing(kind != PlanWorkoutKind.REST) {
                Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                    PillPicker(
                        listOf(false, true),
                        isHard,
                        label = {
                            stringResource(if (it) R.string.plan_hard else R.string.plan_easy)
                        },
                        onPick = { isHard = it },
                    )
                    listOf(minutes, distance, climb).forEach { PlanNumberField(it, writer) }
                }
            }
        }
        PlanTextField(note, R.string.plan_note, isLong = true) { note = it }
    }
    if (pickingDay) {
        DayPicker(
            day,
            last = null,
            onPick = {
                day = it
                writer.error = null
            },
            onClose = { pickingDay = false },
        )
    }
    if (deleting && id != null) {
        DeleteDialog(
            stringResource(R.string.plan_workout_delete_question),
            onDelete = { writer.writeAndClose { it.deletePlanWorkout(id) } },
            onClose = { deleting = false },
        )
    }
}

/** Changes or deletes the key date [id], or adds one on [day]. */
@Composable
fun DateSheet(core: Core, id: String?, day: LocalDate, onClose: () -> Unit) {
    val start =
        if (id == null) PlanDateDraft("", day, day, PlanDateKind.RACE, note = null)
        else core.query(id) { it.planDate(id) }.start(onClose) ?: return
    DateFields(core, id, start, onClose)
}

private enum class End {
    First,
    Last,
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DateFields(core: Core, id: String?, start: PlanDateDraft, onClose: () -> Unit) {
    val writer = rememberSheetWriter(core, onClose)
    var name by rememberSaveable { mutableStateOf(start.name) }
    var kind by rememberSaveable { mutableStateOf(start.kind) }
    var firstDay by rememberSaveable { mutableStateOf(start.firstDay) }
    var lastDay by rememberSaveable { mutableStateOf(start.lastDay) }
    var note by rememberSaveable { mutableStateOf(start.note.orEmpty()) }
    var picking by rememberSaveable { mutableStateOf<End?>(null) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val draft = PlanDateDraft(name, firstDay, lastDay, kind, note.ifEmpty { null })
    AskingSheet(
        hasInput = draft != start && !writer.isWriting,
        onClose,
        writer.state,
        footer = {
            Buttons(
                writer,
                onDelete = if (id == null) null else ({ deleting = true }),
                onSave = {
                    writer.writeAndClose {
                        it.savePlanDate(id, draft, LocalDate.now(), answer = null)
                    }
                },
            )
        },
    ) {
        SheetTitle(stringResource(if (id == null) R.string.plan_date_new else R.string.plan_date))
        PlanTextField(
            name,
            R.string.plan_name,
            isLong = false,
            isError = writer.error is BridgeException.PlanDateNameMissing,
        ) {
            name = it
            writer.error = null
        }
        PillPicker(
            PlanDateKind.entries,
            kind,
            label = { stringResource(it.label) },
            onPick = { kind = it },
        )
        DayRow(R.string.plan_first_day, firstDay, isError = false) { picking = End.First }
        DayRow(
            R.string.plan_last_day,
            lastDay,
            isError = writer.error is BridgeException.PlanDateReversed,
        ) {
            picking = End.Last
        }
        PlanTextField(note, R.string.plan_note, isLong = true) { note = it }
    }
    picking?.let { end ->
        DayPicker(
            if (end == End.First) firstDay else lastDay,
            last = null,
            onPick = {
                if (end == End.First) {
                    val moved = movePlanDate(draft, it)
                    firstDay = moved.firstDay
                    lastDay = moved.lastDay
                } else {
                    lastDay = it
                }
                writer.error = null
            },
            onClose = { picking = null },
        )
    }
    if (deleting && id != null) {
        DeleteDialog(
            stringResource(R.string.plan_date_delete_question, start.name),
            onDelete = {
                writer.writeAndClose {
                    it.deletePlanDate(id, LocalDate.now(), answer = null)
                }
            },
            onClose = { deleting = false },
        )
    }
}

@Composable
private fun SheetTitle(text: String) {
    Text(
        text,
        Modifier.semantics { heading() },
        style = MaterialTheme.typography.titleLarge,
    )
}

/** What went wrong and the actions, which stay below the fields that scroll. */
@Composable
private fun Buttons(
    writer: SheetWriter,
    @StringRes delete: Int = R.string.delete,
    onDelete: (() -> Unit)?,
    onSave: () -> Unit,
) {
    Column(
        Modifier.padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        writer.error?.let { ErrorText(it.text(), Modifier.fillMaxWidth(), TextAlign.Center) }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            onDelete?.let { DeleteButton(stringResource(delete), it) }
            Button(onSave, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.save))
            }
        }
    }
}

@Composable
private fun DayRow(@StringRes label: Int, day: LocalDate, isError: Boolean, onPick: () -> Unit) {
    StartAndEnd(Modifier.fillMaxWidth(), end = { DayButton(day, isError, onPick) }) {
        Text(stringResource(label), style = MaterialTheme.typography.bodyLarge)
    }
}

@Composable
private fun DayButton(day: LocalDate, isError: Boolean, onClick: () -> Unit) {
    val color = if (isError) Palette.error else Palette.accent
    TextButton(onClick, colors = ButtonDefaults.textButtonColors(contentColor = color)) {
        Text(day.withWeekday())
    }
}

@Composable
private fun PlanTextField(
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
