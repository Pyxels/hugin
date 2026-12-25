package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.PillButton
import de.hugin.app.ui.components.StepButton
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.long
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanTypicalWeek
import de.hugin.bridge.PlanTypicalWeekDraft
import de.hugin.bridge.PlanTypicalWorkout
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.planTypicalColumns
import de.hugin.bridge.planTypicalMinutes
import de.hugin.bridge.stepPlanNumber
import java.io.Serializable
import java.time.DayOfWeek
import java.time.LocalDate

/** A workout of the form with a [key] of its own, for a new one has no id. */
private class Entry(val key: Int, val workout: PlanTypicalWorkout)

/** The workouts of a usual week while they are changed. */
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
private data class OpenEntry(val key: Int?, val weekday: DayOfWeek) : Serializable

/** The usual week, or the other one [id]; with [isNew] one more. */
@Composable
fun UsualWeekScreen(
    core: Core,
    id: String?,
    isNew: Boolean,
    today: LocalDate,
    actions: TrainingActions,
) {
    val loaded =
        core.query(id) { hugin ->
            val weeks = hugin.planTypicalWeeks()
            val week =
                if (isNew) null else weeks.find { if (id == null) it.isUsual else it.id == id }
            Triple(week, weeks.size, hugin.planOverview(today).usual?.weeks)
        }
    val (week, count, used) = loaded.start(actions.onBack) ?: return
    Form(
        week,
        isFirst = count == 0,
        hasOthers = count > 1,
        used?.toInt() ?: 0,
        isNew,
        today,
        actions,
    )
}

@Composable
private fun Form(
    week: PlanTypicalWeek?,
    isFirst: Boolean,
    hasOthers: Boolean,
    used: Int,
    isNew: Boolean,
    today: LocalDate,
    actions: TrainingActions,
) {
    val isUsual = !isNew && (week == null || week.isUsual)
    val changes = actions.changes
    val usualName = stringResource(R.string.plan_usual_week)
    val startName = week?.draft?.name ?: if (isUsual) usualName else ""
    var name by rememberSaveable { mutableStateOf(startName) }
    val input =
        rememberSaveable(saver = WorkoutsInput.Saver) {
            WorkoutsInput(week?.draft?.workouts.orEmpty().mapIndexed { at, it -> Entry(at, it) })
        }
    var chosen by rememberSaveable {
        val long = week?.draft?.workouts?.find { it.isLong }
        mutableStateOf((long?.weekday ?: today.dayOfWeek))
    }
    var open by rememberSaveable { mutableStateOf<OpenEntry?>(null) }
    var isDeleting by rememberSaveable { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    val draft = PlanTypicalWeekDraft(name, input.workouts)
    val hasInput = name != startName || input.workouts != week?.draft?.workouts.orEmpty()
    val back = askingBack(hasInput, actions.onBack)
    val title =
        if (isUsual) stringResource(R.string.plan_your_usual_week)
        else startName.ifEmpty { stringResource(R.string.plan_other_week_new) }
    val saved = stringResource(R.string.plan_week_saved)
    val changeTitle =
        stringResource(
            if (isFirst) R.string.plan_set_up
            else if (isUsual) R.string.plan_change_usual_week else R.string.plan_change_week
        )
    fun propose(change: PlanChange, typical: PlanTypicalChange?) =
        changes.propose(
            change,
            changeTitle,
            saved,
            onError = { error = it },
            typical = typical,
        ) {
            if (isUsual) actions.onShowDay(today) else actions.onBack()
        }
    PlanPage(
        title,
        back,
        isForm = true,
        about = stringResource(R.string.plan_usual_about).takeIf { isUsual },
        bottom = {
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                if (week != null && !isUsual) DeleteButton { isDeleting = true }
                MainButton(
                    when {
                        !isUsual -> stringResource(R.string.save)
                        used == 0 -> stringResource(R.string.plan_start_week)
                        else -> pluralStringResource(R.plurals.plan_use_for, used, used)
                    },
                    {
                        propose(
                            PlanChange.SaveTypicalWeek(week?.id, draft),
                            week?.let { PlanTypicalChange(it.draft, draft) },
                        )
                    },
                    Modifier.weight(1f),
                    enabled = !changes.isWriting && input.entries.isNotEmpty(),
                )
            }
        },
    ) {
        HuginCard {
            if (!isUsual) {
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
            val minutes = planTypicalMinutes(draft)
            if (minutes > 0u || draft.workouts.isEmpty()) {
                BigNumber(
                    PlanNumber.WEEK_MINUTES.valueText(minutes),
                    stringResource(R.string.plan_on_foot_word),
                )
            }
            val monday = mondayOf(weekPage(today))
            val columns = planTypicalColumns(draft, monday)
            val pick = { day: LocalDate ->
                chosen = day.dayOfWeek
                if (input.entries.none { it.workout.weekday == day.dayOfWeek }) {
                    open = OpenEntry(null, day.dayOfWeek)
                }
            }
            if (areColumnsNarrow()) DayList(columns, today = null, monday.with(chosen), pick)
            else WeekColumns(columns, today = null, monday.with(chosen), pick, isEdited = true)
        }
        input.entries
            .filter { it.workout.weekday == chosen }
            .forEach { entry ->
                key(entry.key) {
                    EntryCard(
                        entry.workout,
                        onEdit = { open = OpenEntry(entry.key, chosen) },
                        onChange = {
                            input.put(entry.key, it)
                            error = null
                        },
                    )
                }
            }
        if (input.entries.any { it.workout.weekday == chosen }) {
            LineButton(
                stringResource(R.string.plan_workout_add, chosen.long()),
                { open = OpenEntry(null, chosen) },
                Modifier.fillMaxWidth(),
            )
        }
        if (week != null && !isUsual) {
            LineButton(
                stringResource(R.string.plan_make_usual),
                { propose(PlanChange.SetUsualWeek(week.id), typical = null) },
                Modifier.fillMaxWidth(),
                enabled = !changes.isWriting && !hasInput,
            )
        } else if (week != null) {
            LineButton(
                stringResource(
                    if (hasOthers) R.string.plan_other_weeks else R.string.plan_other_week_new
                ),
                {
                    actions.onOpen(
                        if (hasOthers) TrainingPage.UsualWeeks
                        else TrainingPage.UsualWeek(null, isNew = true)
                    )
                },
                Modifier.fillMaxWidth(),
                enabled = !hasInput,
            )
        }
        error?.let { ErrorText(it.text()) }
    }
    open?.let { (edited, weekday) ->
        key(edited ?: -1, weekday.name) {
            // The sheet closes as it was opened.
            val start = remember { input.entries.find { it.key == edited }?.workout }
            TypicalWorkoutSheet(
                start,
                weekday,
                onDone = {
                    input.put(edited, it)
                    chosen = it.weekday
                    error = null
                },
                onDelete = { edited?.let(input::remove) },
                onClose = { open = null },
            )
        }
    }
    if (isDeleting && week != null) {
        val deleted = stringResource(R.string.plan_made_deleted, week.draft.name)
        DeleteDialog(
            stringResource(R.string.plan_other_week_delete_question, week.draft.name),
            onDelete = {
                changes.make(
                    PlanChange.DeleteTypicalWeek(week.id),
                    deleted,
                    onError = { error = it },
                    onDone = actions.onBack,
                )
            },
            onClose = { isDeleting = false },
        )
    }
}

/** A workout of the chosen day with its time to step. */
@Composable
private fun EntryCard(
    workout: PlanTypicalWorkout,
    onEdit: () -> Unit,
    onChange: (PlanTypicalWorkout) -> Unit,
) {
    HuginCard {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (!isLargeFont()) CircleIcon(workout.kind.icon)
            Column(Modifier.weight(1f)) {
                Caption(workout.weekday.long())
                Text(
                    stringResource(workoutTitle(workout.kind, workout.isHard, workout.isLong)),
                    style = MaterialTheme.typography.titleLarge,
                )
            }
            PillButton(
                stringResource(R.string.plan_edit),
                icon = R.drawable.ic_pencil,
                color = Palette.ground,
                onClick = onEdit,
            )
        }
        val number = PlanNumber.WORKOUT_MINUTES
        val minutes = workout.minutes
        if (workout.kind != PlanWorkoutKind.REST) {
            val name = stringResource(number.label)
            Row(
                Modifier.padding(vertical = Space.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val less = minutes?.let { stepPlanNumber(number, it, up = false) }
                val more = stepPlanNumber(number, minutes ?: 0u, up = true)
                StepButton(
                    R.drawable.ic_minus,
                    stringResource(R.string.step_less, name),
                    less != null,
                ) {
                    less?.let { onChange(workout.copy(minutes = it)) }
                }
                Text(
                    minutes?.let { number.valueText(it) } ?: stringResource(R.string.plan_no_time),
                    Modifier.weight(1f),
                    textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.titleLarge,
                )
                StepButton(
                    R.drawable.ic_plus,
                    stringResource(R.string.step_more, name),
                    more != null,
                ) {
                    more?.let { onChange(workout.copy(minutes = it)) }
                }
            }
        }
        if (workout.isLong) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    painterResource(R.drawable.ic_arrow_up),
                    contentDescription = null,
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
                About(stringResource(R.string.plan_long_grows))
            }
        }
    }
}

/** The weeks that single weeks of the plan can use in place of the usual one. */
@Composable
fun UsualWeeksScreen(core: Core, snackbar: SnackbarHostState, actions: TrainingActions) {
    val weeks = core.query { it.planTypicalWeeks() }?.value
    PlanPage(
        stringResource(R.string.plan_other_weeks),
        actions.onBack,
        about = stringResource(R.string.plan_other_weeks_about),
        snackbar = snackbar,
    ) {
        if (weeks == null) return@PlanPage
        weeks
            .filter { !it.isUsual }
            .forEach { week ->
                HuginCard(onClick = { actions.onOpen(TrainingPage.UsualWeek(week.id)) }) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(Space.gap),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text(week.draft.name, style = MaterialTheme.typography.titleMedium)
                            val minutes = planTypicalMinutes(week.draft)
                            if (minutes > 0u) Caption(PlanNumber.WEEK_MINUTES.valueText(minutes))
                        }
                        Chevron()
                    }
                }
            }
        LineButton(
            stringResource(R.string.plan_other_week_new),
            { actions.onOpen(TrainingPage.UsualWeek(null, isNew = true)) },
            Modifier.fillMaxWidth(),
        )
    }
}
