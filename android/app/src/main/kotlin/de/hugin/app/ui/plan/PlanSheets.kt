package de.hugin.app.ui.plan

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.Loaded
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.AskingSheet
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DayPicker
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.PillFlow
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanDateDraft
import de.hugin.bridge.PlanDateKind
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanOwnChanges
import de.hugin.bridge.PlanTypicalWeek
import de.hugin.bridge.PlanWeekDraft
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.PlanWorkoutLinks
import de.hugin.bridge.movePlanDate
import java.time.LocalDate

/**
 * What a sheet starts with. It stays while the sheet is open, for the sheet closes as it was. One
 * that is gone closes it.
 */
@Composable
fun <T : Any> Loaded<T?>?.start(onClose: () -> Unit): T? {
    var start by remember { mutableStateOf<T?>(null) }
    if (start == null) start = this?.value
    val isGone = this != null && start == null
    LaunchedEffect(isGone) { if (isGone) onClose() }
    return start
}

/** The targets, the phase and the marks of the week of [day], or removes it. */
@Composable
fun WeekSheet(core: Core, day: LocalDate, onClose: () -> Unit) {
    val loaded =
        core.query(day) { hugin ->
            val week = hugin.planWeek(day, LocalDate.now())
            (week.state as? PlanWeekState.InPlan)?.let { it.draft to week.canBeFilled }
        }
    val typicalWeeks = core.query { it.planTypicalWeeks() }?.value ?: return
    val (start, canBeFilled) = loaded.start(onClose) ?: return
    WeekFields(core, day, start, typicalWeeks.takeIf { canBeFilled }, onClose)
}

/** Without [typicalWeeks] no day is left to fill, so none is offered. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WeekFields(
    core: Core,
    day: LocalDate,
    start: PlanWeekDraft,
    typicalWeeks: List<PlanTypicalWeek>?,
    onClose: () -> Unit,
) {
    val writer = rememberSheetWriter(core, onClose)
    val minutes = rememberPlanNumber(PlanNumber.WEEK_MINUTES, start.minutes)
    val climb = rememberPlanNumber(PlanNumber.WEEK_CLIMB, start.climb)
    val longest = rememberPlanNumber(PlanNumber.WEEK_LONGEST, start.longest)
    var phase by rememberSaveable { mutableStateOf(start.phase.orEmpty()) }
    var note by rememberSaveable { mutableStateOf(start.note.orEmpty()) }
    var isKey by rememberSaveable { mutableStateOf(start.isKey) }
    var isLighter by rememberSaveable { mutableStateOf(start.isLighter) }
    var typicalWeek by rememberSaveable { mutableStateOf(start.typicalWeek) }
    var question by rememberSaveable { mutableStateOf<OwnChangesQuestion?>(null) }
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
            typicalWeek = typicalWeek,
        )
    val numbers = listOf(minutes, climb, longest)
    fun save(answer: PlanOwnChanges?) {
        writer.error = numbers.problem()
        if (writer.error != null) return
        writer.writeAsking(onAsk = { question = it }) {
            it.savePlanWeek(day, draft, LocalDate.now(), answer)
        }
    }
    AskingSheet(
        hasInput = (draft != start || numbers.problem() != null) && !writer.isDone,
        onClose,
        writer.state,
        isBusy = writer.isWriting && !writer.isDone || question != null,
        footer = {
            SheetButtons(
                writer.error,
                delete = R.string.plan_week_remove,
                onDelete = { removing = true },
                onSave = { save(answer = null) },
            )
        },
    ) {
        SheetTitle(stringResource(R.string.plan_week))
        PlanTextField(phase, R.string.plan_phase, isLong = false) { phase = it }
        numbers.forEach { PlanNumberField(it, writer.error) { writer.error = null } }
        if (typicalWeeks != null) {
            Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
                Label(stringResource(R.string.plan_typical_week))
                if (typicalWeeks.isEmpty()) {
                    Caption(stringResource(R.string.plan_typical_weeks_about))
                } else {
                    PillFlow(
                        listOf(null) + typicalWeeks,
                        typicalWeeks.find { it.id == typicalWeek },
                        label = {
                            it?.draft?.name ?: stringResource(R.string.plan_typical_week_none)
                        },
                        onPick = {
                            typicalWeek = it?.id
                            writer.error = null
                        },
                    )
                }
            }
        }
        SwitchRow(stringResource(R.string.plan_key_week), null, isKey) { isKey = it }
        SwitchRow(stringResource(R.string.plan_lighter_week), null, isLighter) { isLighter = it }
        PlanTextField(note, R.string.plan_note, isLong = true) { note = it }
    }
    question?.let {
        OwnChangesDialog(
            it,
            onAnswer = { answer ->
                question = null
                save(answer)
            },
            onClose = { question = null },
        )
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

/** What a form began with is kept with its input: only what differs from it is saved. */
private val DraftSaver =
    listSaver<PlanWorkoutDraft, Any?>(
        save = {
            val sizes = listOf(it.minutes, it.distance, it.climb).map { size -> size?.toInt() }
            listOf(it.day, it.kind, it.isHard, it.note) + sizes
        },
        restore = {
            val sizes = it.drop(4).map { size -> (size as Int?)?.toUInt() }
            PlanWorkoutDraft(
                day = it[0] as LocalDate,
                kind = it[1] as PlanWorkoutKind,
                isHard = it[2] as Boolean,
                minutes = sizes[0],
                distance = sizes[1],
                climb = sizes[2],
                note = it[3] as String?,
            )
        },
    )

/** Changes, moves or deletes the workout [id], or adds one on [day]. */
@Composable
fun WorkoutSheet(core: Core, id: String?, day: LocalDate, onClose: () -> Unit) {
    val loaded =
        if (id == null) null
        else
            core.query(id) { hugin ->
                val today = LocalDate.now()
                hugin.planWorkout(id, today)?.let { it to hugin.planWorkoutLinks(id, today) }
            }
    val workout = if (id == null) null else (loaded.start(onClose) ?: return).first
    val start =
        rememberSaveable(saver = DraftSaver) {
            workout?.draft
                ?: PlanWorkoutDraft(
                    day = day,
                    kind = PlanWorkoutKind.RUN,
                    isHard = false,
                    minutes = null,
                    distance = null,
                    climb = null,
                    note = null,
                )
        }
    val changes = workout?.let { listOfNotNull(it.added?.text(), it.plannedText()) }.orEmpty()
    WorkoutFields(core, id, start, changes, loaded?.value?.second, onClose)
}

/** It starts as the week shows it, with the [changes] to the plan. The [links] are as saved. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WorkoutFields(
    core: Core,
    id: String?,
    start: PlanWorkoutDraft,
    changes: List<String>,
    links: PlanWorkoutLinks?,
    onClose: () -> Unit,
) {
    val writer = rememberSheetWriter(core, onClose)
    var day by rememberSaveable { mutableStateOf(start.day) }
    val input = rememberWorkoutInput(start)
    var pickingDay by rememberSaveable { mutableStateOf(false) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val draft = input.draft(day)
    val numbers = input.numbers
    AskingSheet(
        hasInput = (draft != start || numbers.problem() != null) && !writer.isDone,
        onClose,
        writer.state,
        footer = {
            SheetButtons(
                writer.error,
                onDelete = if (id == null) null else ({ deleting = true }),
                onSave = {
                    writer.error = numbers.problem()
                    if (writer.error == null)
                        writer.writeAndClose { it.savePlanWorkout(id, start, draft) }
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
        if (id != null && links != null && input.kind != PlanWorkoutKind.REST) {
            DoneFields(links) { correction ->
                writer.error = null
                writer.write({ it.correctPlanWorkout(id, correction) }) { false }
            }
        }
        if (changes.isNotEmpty()) Column { changes.forEach { Caption(it) } }
        WorkoutInputs(input, writer.error, onEdited = { writer.error = null })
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
    var question by rememberSaveable { mutableStateOf<OwnChangesQuestion?>(null) }
    // Whether the question is about deleting the date.
    var asksToDelete by rememberSaveable { mutableStateOf(false) }
    val draft = PlanDateDraft(name, firstDay, lastDay, kind, note.ifEmpty { null })
    fun write(isDelete: Boolean, answer: PlanOwnChanges?) {
        asksToDelete = isDelete
        writer.writeAsking(onAsk = { question = it }) {
            if (isDelete && id != null) it.deletePlanDate(id, LocalDate.now(), answer)
            else it.savePlanDate(id, draft, LocalDate.now(), answer)
        }
    }
    AskingSheet(
        hasInput = draft != start && !writer.isDone,
        onClose,
        writer.state,
        // Deleting may ask too, without any input.
        isBusy = writer.isWriting && !writer.isDone || question != null,
        footer = {
            SheetButtons(
                writer.error,
                onDelete = if (id == null) null else ({ deleting = true }),
                onSave = { write(isDelete = false, answer = null) },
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
    question?.let {
        OwnChangesDialog(
            it,
            onAnswer = { answer ->
                question = null
                write(asksToDelete, answer)
            },
            onClose = { question = null },
        )
    }
    if (deleting && id != null) {
        DeleteDialog(
            stringResource(R.string.plan_date_delete_question, start.name),
            onDelete = { write(isDelete = true, answer = null) },
            onClose = { deleting = false },
        )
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
