package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.AskingSheet
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.components.rememberSheetCloser
import de.hugin.app.ui.short
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanTypicalWorkout
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.canPlanWorkoutBeLong
import de.hugin.bridge.checkPlanTypicalWorkout
import java.time.DayOfWeek
import java.time.LocalDate

/**
 * Changes, moves or deletes the workout [opened] of a usual week, or adds one on [weekday]. The
 * form saves it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TypicalWorkoutSheet(
    opened: PlanTypicalWorkout?,
    weekday: DayOfWeek,
    onDone: (PlanTypicalWorkout) -> Unit,
    onDelete: () -> Unit,
    onClose: () -> Unit,
) {
    val start =
        opened
            ?: PlanTypicalWorkout(
                id = null,
                weekday = weekday,
                isLong = false,
                kind = PlanWorkoutKind.RUN,
                isHard = false,
                minutes = null,
                distance = null,
                climb = null,
                note = null,
            )
    val input = rememberWorkoutInput(start.onAnyDay())
    var day by rememberSaveable { mutableStateOf(start.weekday) }
    var isLong by rememberSaveable { mutableStateOf(start.isLong) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var isDone by remember { mutableStateOf(false) }
    val closer = rememberSheetCloser(onClose)
    val draft =
        PlanTypicalWorkout(
            id = start.id,
            weekday = day,
            isLong = isLong,
            kind = input.kind,
            isHard = input.isHard,
            minutes = input.minutes.value,
            distance = input.distance.value,
            climb = input.climb.value,
            note = input.note.ifEmpty { null },
        )
    fun done() {
        error = input.numbers.problem()
        if (error != null) return
        try {
            val checked = checkPlanTypicalWorkout(draft)
            closer.close {
                isDone = true
                onDone(checked)
            }
        } catch (e: BridgeException) {
            error = e
        }
    }
    AskingSheet(
        hasInput = (draft != start || input.numbers.problem() != null) && !isDone,
        onClose,
        closer.state,
        footer = {
            SheetButtons(
                error,
                save = R.string.ok,
                onDelete = if (opened == null) null else ({ deleting = true }),
                onSave = ::done,
            )
        },
    ) {
        SheetTitle(
            stringResource(
                if (opened == null) R.string.plan_add_workout else R.string.plan_edit_workout
            )
        )
        WorkoutInputs(
            input,
            start.kind,
            error,
            onEdited = { error = null },
            day = {
                PillPicker(DayOfWeek.entries, day, label = { it.short() }, onPick = { day = it })
            },
        ) {
            Column {
                Appearing(canPlanWorkoutBeLong(input.kind, input.isHard)) {
                    SwitchRow(
                        stringResource(R.string.plan_long),
                        stringResource(R.string.plan_long_about),
                        isLong,
                    ) {
                        isLong = it
                    }
                }
            }
        }
    }
    if (deleting) {
        DeleteDialog(
            stringResource(R.string.plan_workout_delete_question),
            onDelete = {
                onDelete()
                onClose()
            },
            onClose = { deleting = false },
        )
    }
}

/** For what shows the workouts of the plan. The day is not shown. */
fun PlanTypicalWorkout.onAnyDay() =
    PlanWorkoutDraft(
        day = LocalDate.ofEpochDay(0),
        kind = kind,
        isHard = isHard,
        minutes = minutes,
        distance = distance,
        climb = climb,
        note = note,
    )
