package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.components.ScrollToProblem
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.long
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanOwnChanges
import de.hugin.bridge.PlanTypicalWeekDraft
import de.hugin.bridge.PlanTypicalWorkout
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import java.io.Serializable
import java.time.DayOfWeek
import java.time.LocalDate
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/** A workout of the form with a [key] of its own, for a new one has no id. */
private class Entry(val key: Int, val workout: PlanTypicalWorkout)

/** The workouts of a typical week while they are changed. */
private class WorkoutsInput(entries: List<Entry>) {
    var entries by mutableStateOf(entries)
        private set

    val workouts: List<PlanTypicalWorkout>
        get() = entries.map { it.workout }

    /** Puts it in the place of [key], or at the end without one. Only one is the long one. */
    fun put(key: Int?, workout: PlanTypicalWorkout) {
        val others =
            if (!workout.isLong) entries
            else entries.map { Entry(it.key, it.workout.copy(isLong = false)) }
        val new = Entry(key ?: ((entries.maxOfOrNull { it.key } ?: 0) + 1), workout)
        entries = if (key == null) others + new else others.map { if (it.key == key) new else it }
    }

    fun remove(key: Int) {
        entries = entries.filter { it.key != key }
    }

    companion object {
        val Saver =
            listSaver<WorkoutsInput, Any?>(
                save = { input -> input.entries.map { it.saved() } },
                restore = { saved -> WorkoutsInput(saved.map { restored(it as List<*>) }) },
            )

        private fun Entry.saved(): ArrayList<Any?> =
            arrayListOf(
                key,
                workout.id,
                workout.weekday.name,
                workout.isLong,
                workout.kind.name,
                workout.isHard,
                workout.minutes?.toInt(),
                workout.distance?.toInt(),
                workout.climb?.toInt(),
                workout.note,
            )

        private fun restored(saved: List<*>): Entry {
            val next = saved.iterator()
            return Entry(
                next.next() as Int,
                PlanTypicalWorkout(
                    id = next.next() as String?,
                    weekday = DayOfWeek.valueOf(next.next() as String),
                    isLong = next.next() as Boolean,
                    kind = PlanWorkoutKind.valueOf(next.next() as String),
                    isHard = next.next() as Boolean,
                    minutes = (next.next() as Int?)?.toUInt(),
                    distance = (next.next() as Int?)?.toUInt(),
                    climb = (next.next() as Int?)?.toUInt(),
                    note = next.next() as String?,
                ),
            )
        }
    }
}

/** The sheet over the form: of the workout [key], or of a new one on [weekday]. */
private data class OpenWorkout(val key: Int?, val weekday: DayOfWeek) : Serializable

/** Creates a typical week, or changes or deletes that of [id]. */
@Composable
fun TypicalWeekForm(core: Core, id: String?, onBack: () -> Unit) {
    val draft =
        if (id == null) PlanTypicalWeekDraft("", emptyList())
        else {
            val loaded = core.query(id) { hugin -> hugin.planTypicalWeeks().find { it.id == id } }
            loaded?.value?.draft ?: return
        }
    Form(core, id, draft, onBack)
}

/** Starts from [draft], whatever it is later. */
@Composable
private fun Form(core: Core, id: String?, draft: PlanTypicalWeekDraft, onBack: () -> Unit) {
    var name by rememberSaveable { mutableStateOf(draft.name) }
    val input =
        rememberSaveable(saver = WorkoutsInput.Saver) {
            WorkoutsInput(draft.workouts.mapIndexed { at, workout -> Entry(at, workout) })
        }
    var open by rememberSaveable { mutableStateOf<OpenWorkout?>(null) }
    var question by rememberSaveable { mutableStateOf<OwnChangesQuestion?>(null) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var isSaving by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val scroll = rememberScrollState()

    fun save(answer: PlanOwnChanges?) {
        if (isSaving) return
        isSaving = true
        error = null
        val typed = PlanTypicalWeekDraft(name, input.workouts)
        scope.launch {
            try {
                val saved = core.write {
                    it.savePlanTypicalWeek(id, typed, LocalDate.now(), answer)
                }
                ensureActive()
                question = saved.question()
                if (question == null) onBack() else isSaving = false
            } catch (e: BridgeException) {
                error = e
                isSaving = false
            }
        }
    }

    val hasInput = name != draft.name || input.workouts != draft.workouts
    val back = askingBack(hasInput, onBack)
    Scaffold { padding ->
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding)
                .imePadding()
                .verticalScroll(scroll)
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(
                stringResource(
                    if (id == null) R.string.plan_typical_week_new else R.string.plan_typical_week
                ),
                back,
            )
            HuginCard {
                PlanTextField(
                    name,
                    R.string.plan_name,
                    isLong = false,
                    isError = error is BridgeException.PlanTypicalWeekNameMissing,
                ) {
                    name = it
                    error = null
                }
            }
            DayOfWeek.entries.forEach { weekday ->
                val title = weekday.long()
                WorkoutsCard(
                    title,
                    stringResource(R.string.plan_workout_add, title),
                    onAdd = { open = OpenWorkout(null, weekday) },
                ) {
                    MovingRows(
                        input.entries.filter { it.workout.weekday == weekday },
                        { it.key },
                    ) { entry ->
                        WorkoutRow(entry.workout.onAnyDay(), entry.workout.isLong) {
                            open = OpenWorkout(entry.key, weekday)
                        }
                    }
                }
            }
            val problem = error?.text()
            ScrollToProblem(problem, scroll)
            problem?.let { ErrorText(it, Modifier.padding(horizontal = Space.tight)) }
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                if (id != null) DeleteButton { deleting = true }
                Button(
                    { save(answer = null) },
                    Modifier.weight(1f).heightIn(min = Space.touchTarget),
                ) {
                    Text(stringResource(R.string.save))
                }
            }
        }
    }
    open?.let { (edited, weekday) ->
        key(edited ?: -1) {
            // The sheet closes as it was opened.
            val start = remember { input.entries.find { it.key == edited }?.workout }
            TypicalWorkoutSheet(
                start,
                weekday,
                onDone = {
                    input.put(edited, it)
                    error = null
                },
                onDelete = { edited?.let(input::remove) },
                onClose = { open = null },
            )
        }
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
    if (deleting && id != null) {
        DeleteDialog(
            stringResource(R.string.plan_typical_week_delete_question, draft.name),
            onDelete = {
                core.send { it.deletePlanTypicalWeek(id) }
                onBack()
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
