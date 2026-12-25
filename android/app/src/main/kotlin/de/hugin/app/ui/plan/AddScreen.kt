package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.AppLocale
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DayPicker
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.ScrollToProblem
import de.hugin.app.ui.components.Segments
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.SeasonMark
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanDateDraft
import de.hugin.bridge.PlanDateKind
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanPickedDays
import de.hugin.bridge.PlanPreview
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.planDaysAhead
import de.hugin.bridge.tapPlanDay
import java.time.LocalDate
import java.time.LocalDateTime

/** What can be added to the plan. */
private enum class AddKind(@DrawableRes val icon: Int, @StringRes val label: Int) {
    Workout(R.drawable.ic_run, R.string.plan_workout),
    Race(R.drawable.ic_flag, R.string.plan_race),
    TimeOff(R.drawable.ic_suitcase, R.string.plan_time_off),
    Note(R.drawable.ic_note, R.string.plan_note),
}

/** What a form on [AddScreen] has over it, and what it says about the others there. */
private class AddTab(
    /** Whether something was typed in another form, which would be lost too. */
    val hasOthers: Boolean,
    val onInput: (Boolean) -> Unit,
    val header: @Composable () -> Unit,
    /** The first field of a note: whether it is for a day or a week. */
    val scope: (@Composable () -> Unit)?,
)

/** Adds a workout, a race, days off or a note, beginning with [day]. */
@Composable
fun AddScreen(core: Core, day: LocalDate, now: LocalDateTime, actions: TrainingActions) {
    var kind by rememberSaveable { mutableStateOf(AddKind.Workout) }
    // Whether a note is for a whole week.
    var isWeek by rememberSaveable { mutableStateOf(false) }
    val form = if (kind == AddKind.Note && isWeek) "week" else kind.name
    var typed by rememberSaveable { mutableStateOf(listOf<String>()) }
    val states = rememberSaveableStateHolder()
    val tab =
        AddTab(
            hasOthers = typed.any { it != form },
            onInput = { typed = if (it) typed - form + form else typed - form },
            header = { AddTabs(kind) { kind = it } },
            scope =
                if (kind == AddKind.Note) {
                    { NoteScope(isWeek) { isWeek = it } }
                } else null,
        )
    val add = stringResource(R.string.plan_add)
    // What was typed for another kind is still there when it is chosen again.
    states.SaveableStateProvider(form) {
        val date =
            @Composable { of: PlanDateKind ->
                DateForm(core, null, newDate(day, of), add, now, actions, tab)
            }
        when (kind) {
            AddKind.Workout ->
                WorkoutForm(core, null, newWorkout(day), add, now.toLocalDate(), actions, tab)
            AddKind.Race -> date(PlanDateKind.RACE)
            AddKind.TimeOff -> date(PlanDateKind.TIME_OFF)
            AddKind.Note ->
                if (isWeek) WeekNoteForm(core, day, add, now, actions, tab)
                else date(PlanDateKind.NOTE)
        }
    }
}

private fun newWorkout(day: LocalDate) =
    PlanWorkoutDraft(
        day = day,
        kind = PlanWorkoutKind.RUN,
        isHard = false,
        minutes = null,
        distance = null,
        climb = null,
        note = null,
    )

private fun newDate(day: LocalDate, kind: PlanDateKind) =
    PlanDateDraft(
        name = "",
        firstDay = day,
        lastDay = day,
        kind = kind,
        note = null,
        sport = null,
        minutes = null,
        distance = null,
        climb = null,
    )

@Composable
private fun AddTabs(selected: AddKind, onPick: (AddKind) -> Unit) {
    val inRow = if (isLargeFont()) 2 else AddKind.entries.size
    Column(
        Modifier.selectableGroup(),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        AddKind.entries.chunked(inRow).forEach { row ->
            Row(
                Modifier.height(IntrinsicSize.Min),
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                row.forEach { kind ->
                    val isSelected = kind == selected
                    Column(
                        Modifier.weight(1f)
                            .fillMaxHeight()
                            .heightIn(min = SeasonMark.tab)
                            .clip(MaterialTheme.shapes.small)
                            .background(if (isSelected) Palette.accent else Palette.surface)
                            .selectable(isSelected, role = Role.Tab) { onPick(kind) },
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement =
                            Arrangement.spacedBy(Space.tight, Alignment.CenterVertically),
                    ) {
                        Icon(
                            painterResource(kind.icon),
                            contentDescription = null,
                            Modifier.size(IconSize.large),
                            tint = if (isSelected) Palette.onAccent else Palette.accent,
                        )
                        Text(
                            stringResource(kind.label),
                            color = if (isSelected) Palette.onAccent else Palette.text,
                            textAlign = TextAlign.Center,
                            style = MaterialTheme.typography.labelLarge,
                        )
                    }
                }
            }
        }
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

@Composable
fun EditWorkoutScreen(core: Core, id: String, today: LocalDate, actions: TrainingActions) {
    val workout = core.query(id) { it.planWorkout(id, today) }.start(actions.onBack) ?: return
    val title = stringResource(R.string.plan_edit_workout)
    WorkoutForm(core, id, workout.draft, title, today, actions, name = workout.title())
}

/** The workout [id], or a new one, as it is [opened] with the [name]. */
@Composable
private fun WorkoutForm(
    core: Core,
    id: String?,
    opened: PlanWorkoutDraft,
    title: String,
    today: LocalDate,
    actions: TrainingActions,
    tab: AddTab? = null,
    name: String = opened.title(),
) {
    val start = rememberSaveable(saver = DraftSaver) { opened }
    var day by rememberSaveable { mutableStateOf(start.day) }
    val input = rememberWorkoutInput(start)
    var isPicking by rememberSaveable { mutableStateOf(false) }
    val draft = input.draft(day)
    val isSameKind = draft.kind == start.kind && draft.isHard == start.isHard
    val saved =
        stringResource(
            if (id == null) R.string.plan_made_added else R.string.plan_made_saved,
            if (isSameKind) name else draft.title(),
        )
    val deleted = stringResource(R.string.plan_made_deleted, name)
    PlanForm(
        title,
        stringResource(if (id == null) R.string.plan_save_workout else R.string.save),
        hasInput = draft != start || input.numbers.problem() != null,
        problem = { input.numbers.problem() },
        change = PlanChange.SaveWorkout(id, start.takeIf { id != null }, draft),
        message = saved,
        day = day,
        actions,
        tab,
        delete =
            id?.let {
                Deletion(
                    PlanChange.DeleteWorkout(it),
                    stringResource(R.string.plan_workout_delete_question),
                    deleted,
                )
            },
    ) { error, onEdited ->
        tab?.header()
        HuginCard {
            FieldColumn {
                WorkoutInputs(
                    input,
                    start.kind,
                    error,
                    onEdited,
                    day = {
                        DayField(day, error is BridgeException.PlanDayOutside) { isPicking = true }
                    },
                )
            }
        }
        if (isPicking) {
            DayPicker(
                day,
                last = null,
                onPick = {
                    day = it
                    onEdited()
                },
                onClose = { isPicking = false },
            )
        }
    }
}

@Composable
fun FieldColumn(content: @Composable ColumnScope.() -> Unit) =
    Column(verticalArrangement = Arrangement.spacedBy(Space.gap), content = content)

@Composable
private fun DayField(day: LocalDate, isError: Boolean = false, onClick: () -> Unit) =
    PickField(stringResource(R.string.plan_day), day.withWeekday(), isError, onClick)

/** What a form deletes after its [question]. */
private class Deletion(val change: PlanChange, val question: String, val message: String)

/**
 * A form for one [change], which asks before what was typed is lost. It is saved at once, or first
 * shown before and after when it changes several days; [isShown] when the form does that itself. It
 * waits until what it changes [isReady].
 */
@Composable
private fun PlanForm(
    title: String,
    save: String,
    hasInput: Boolean,
    problem: () -> BridgeException?,
    change: PlanChange,
    message: String,
    day: LocalDate,
    actions: TrainingActions,
    tab: AddTab? = null,
    delete: Deletion? = null,
    isShown: Boolean = false,
    isReady: Boolean = true,
    fields: @Composable ColumnScope.(BridgeException?, onEdited: () -> Unit) -> Unit,
) {
    val changes = actions.changes
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var isDeleting by rememberSaveable { mutableStateOf(false) }
    val scroll = rememberScrollState()
    val back = askingBack(hasInput || tab?.hasOthers == true, actions.onBack)
    LaunchedEffect(hasInput) { tab?.onInput(hasInput) }
    val done = { actions.onShowDay(day) }
    PlanPage(
        title,
        back,
        isForm = true,
        scroll = scroll,
        bottom = {
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                if (delete != null) DeleteButton { isDeleting = true }
                MainButton(
                    save,
                    {
                        error = problem()
                        if (error != null) return@MainButton
                        val onError = { e: BridgeException -> error = e }
                        if (isShown) changes.make(change, message, onError, onDone = done)
                        else changes.propose(change, title, message, onError, onDone = done)
                    },
                    Modifier.weight(1f),
                    enabled = isReady && !changes.isWriting,
                )
            }
        },
    ) {
        fields(error) { error = null }
        val text = error?.text()
        ScrollToProblem(text, scroll)
        text?.let { ErrorText(it) }
    }
    if (isDeleting && delete != null) {
        DeleteDialog(
            delete.question,
            onDelete = {
                changes.make(delete.change, delete.message, { error = it }, onDone = done)
            },
            onClose = { isDeleting = false },
        )
    }
}

@Composable
fun EditDateScreen(core: Core, id: String, now: LocalDateTime, actions: TrainingActions) {
    val start = core.query(id) { it.planDate(id) }.start(actions.onBack) ?: return
    val title =
        stringResource(
            when (start.kind) {
                PlanDateKind.RACE -> R.string.plan_edit_race
                PlanDateKind.TIME_OFF -> R.string.plan_edit_time_off
                PlanDateKind.NOTE -> R.string.plan_edit_note
            }
        )
    DateForm(core, id, start, title, now, actions)
}

/** A race, days off or a note, the [start] of which says which. */
@Composable
private fun DateForm(
    core: Core,
    id: String?,
    start: PlanDateDraft,
    title: String,
    now: LocalDateTime,
    actions: TrainingActions,
    tab: AddTab? = null,
) {
    val today = now.toLocalDate()
    val isRace = start.kind == PlanDateKind.RACE
    val isTimeOff = start.kind == PlanDateKind.TIME_OFF
    var name by rememberSaveable { mutableStateOf(start.name) }
    var sport by rememberSaveable { mutableStateOf(start.sport ?: PlanWorkoutKind.RUN) }
    var firstDay by rememberSaveable { mutableStateOf(start.firstDay) }
    var lastDay by rememberSaveable { mutableStateOf(start.lastDay) }
    // Days off opened from a day begin with it.
    var awaitsLast by rememberSaveable {
        mutableStateOf(id == null && isTimeOff && start.firstDay != today)
    }
    var note by rememberSaveable { mutableStateOf(start.note.orEmpty()) }
    val minutes = rememberPlanNumber(PlanNumber.WORKOUT_MINUTES, start.minutes)
    val distance = rememberPlanNumber(PlanNumber.WORKOUT_DISTANCE, start.distance)
    val climb = rememberPlanNumber(PlanNumber.WORKOUT_CLIMB, start.climb)
    val numbers = listOf(minutes, distance, climb)
    val timeOff = stringResource(R.string.plan_time_off)
    val draft =
        PlanDateDraft(
            name = if (isTimeOff) name.ifBlank { timeOff } else name,
            firstDay = firstDay,
            lastDay = lastDay,
            kind = start.kind,
            note = note.ifEmpty { null },
            sport = if (sport == PlanWorkoutKind.RUN && start.sport == null) null else sport,
            minutes = minutes.value,
            distance = distance.value,
            climb = climb.value,
        )
    val change = PlanChange.SaveDate(id, draft)
    val (previewed, preview) = core.previewOf(change, today) ?: (null to null)
    PlanForm(
        title,
        stringResource(
            when {
                id != null -> R.string.save
                isRace -> R.string.plan_save_race
                isTimeOff -> R.string.plan_save_time_off
                else -> R.string.plan_save_note
            }
        ),
        hasInput = draft.copy(name = name) != start || numbers.problem() != null,
        problem = { numbers.problem() },
        change,
        message =
            stringResource(
                if (id == null) R.string.plan_made_added else R.string.plan_made_saved,
                draft.name,
            ),
        day = firstDay,
        actions,
        tab,
        delete =
            id?.let {
                Deletion(
                    PlanChange.DeleteDate(it),
                    stringResource(R.string.plan_date_delete_question, start.name),
                    stringResource(R.string.plan_made_deleted, start.name),
                )
            },
        isShown = isTimeOff && preview != null && previewed == change,
    ) { error, onEdited ->
        tab?.header()
        HuginCard {
            FieldColumn {
                tab?.scope?.invoke()
                PlanTextField(
                    name,
                    R.string.plan_name,
                    isLong = false,
                    isError = error is BridgeException.PlanDateNameMissing,
                ) {
                    name = it
                    onEdited()
                }
                if (isRace) {
                    KindChips(RaceSports, sport) {
                        sport = it
                        onEdited()
                    }
                }
                DaysField(PlanPickedDays(firstDay, lastDay, awaitsLast), today, isTimeOff) {
                    firstDay = it.first
                    lastDay = it.last
                    awaitsLast = it.awaitsLast
                    onEdited()
                }
                if (isRace) {
                    listOf(distance, climb, minutes).forEach {
                        PlanNumberField(it, error, onEdited)
                    }
                }
                PlanTextField(note, R.string.plan_note, isLong = true) { note = it }
            }
        }
        if (isRace) RaceInSeason(core, firstDay, preview, today)
        if (isTimeOff && preview != null) TimeOffPicture(preview, today)
    }
}

/** What a race can be. */
val RaceSports =
    listOf(PlanWorkoutKind.RUN, PlanWorkoutKind.HIKE, PlanWorkoutKind.BIKE, PlanWorkoutKind.TOURING)

/**
 * What the change would lead to, or null while it cannot be made, with the change it is of: the one
 * before for a moment after an edit.
 */
@Composable
private fun Core.previewOf(change: PlanChange, today: LocalDate): Pair<PlanChange, PlanPreview?>? =
    query(change, today) {
            change to
                try {
                    it.tryPlanChange(change, today)
                } catch (_: BridgeException) {
                    // Such as a name that is missing. Saving says so.
                    null
                }
        }
        ?.value

/** 26 Apr to 2 May with 7 days, picked in a calendar that always [isOpen] for days off. */
@Composable
private fun DaysField(
    days: PlanPickedDays,
    today: LocalDate,
    isOpen: Boolean,
    onPick: (PlanPickedDays) -> Unit,
) {
    var isPicking by rememberSaveable { mutableStateOf(false) }
    val count = planDaysAhead(days.last, days.first) + 1
    val countText = pluralStringResource(R.plurals.plan_count_days, count, count)
    if (isOpen) {
        Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
            StartAndEnd(Modifier.fillMaxWidth(), end = { Caption(countText) }) {
                Text(
                    range(days.first, days.last, today),
                    style = MaterialTheme.typography.titleMedium,
                )
            }
            DaysCalendar(days, today) { onPick(tapPlanDay(days, it)) }
        }
        return
    }
    // The second tap of a double one would start the days anew.
    Column(Modifier.ignoringTapsAfter(isPicking to days, SETTLE_MILLIS)) {
        PickField(
            stringResource(if (count == 1) R.string.plan_day else R.string.plan_days),
            if (count == 1) days.first.withWeekday()
            else
                stringResource(
                    R.string.plan_days_count,
                    range(days.first, days.last, today),
                    countText,
                ),
        ) {
            isPicking = !isPicking
        }
        Appearing(isPicking, above = Space.gap) {
            Column { DaysCalendar(days, today) { onPick(tapPlanDay(days, it)) } }
        }
    }
}

/** In 44 days: where the race lies in the season. */
@Composable
private fun RaceInSeason(core: Core, day: LocalDate, preview: PlanPreview?, today: LocalDate) {
    val items = core.query(today) { it.planOverview(today).items }?.value ?: return
    val monday = mondayOf(weekPage(day))
    val sums = preview?.weeks?.find { it.monday == monday }?.after
    val days = planDaysAhead(day, today)
    HuginCard {
        StartAndEnd(
            Modifier.fillMaxWidth(),
            end = {
                // A race without its time adds nothing to say.
                sums
                    ?.takeIf { it.minutes > 0u }
                    ?.let {
                        Caption(
                            stringResource(
                                if (it.lacksRace) R.string.plan_and_race
                                else R.string.plan_with_race,
                                PlanNumber.WEEK_MINUTES.valueText(it.minutes),
                            ),
                            Modifier.padding(start = Space.gap),
                        )
                    }
            },
        ) {
            Text(
                if (days > 0)
                    pluralStringResource(R.plurals.plan_in_days, days, days).replaceFirstChar {
                        it.uppercase(AppLocale)
                    }
                else day.withWeekday(),
                style = MaterialTheme.typography.titleMedium,
            )
        }
        SeasonStrip(items, monday, today)
    }
}

/** What changes for the days off. */
@Composable
private fun TimeOffPicture(preview: PlanPreview, today: LocalDate) {
    val gone = preview.workouts.count { it.after == null }
    if (preview.pictures.isEmpty()) return
    val more = preview.pictures.size - 1
    HuginCard {
        WeekPicture(
            preview,
            today,
            ColumnLook.Week,
            if (gone == 0) null else pluralStringResource(R.plurals.plan_workouts_go, gone, gone),
        )
        if (more > 0) Caption(pluralStringResource(R.plurals.plan_more_weeks_change, more, more))
    }
}

/** A note for a whole week of the plan, as a part of its goals. */
@Composable
private fun WeekNoteForm(
    core: Core,
    day: LocalDate,
    title: String,
    now: LocalDateTime,
    actions: TrainingActions,
    tab: AddTab,
) {
    val today = now.toLocalDate()
    var shown by rememberSaveable { mutableStateOf(day) }
    var isPicking by rememberSaveable { mutableStateOf(false) }
    val monday = mondayOf(weekPage(shown))
    val week =
        core.query(monday) {
            monday to (it.planTraining(monday, now)?.week?.state as? PlanWeekState.InPlan)?.draft
        }
    // Null keeps what the week has.
    var typed by rememberSaveable { mutableStateOf<String?>(null) }
    val read = week?.value?.takeIf { it.first == monday }
    val old = read?.second
    val note = typed ?: old?.note.orEmpty()
    PlanForm(
        title,
        stringResource(R.string.plan_save_note),
        hasInput = typed != null && typed != old?.note.orEmpty(),
        // Another week would come into the plan by it.
        problem = { if (old == null) BridgeException.PlanDayOutside() else null },
        change = PlanChange.SaveWeek(monday, (old ?: EmptyWeek).copy(note = note.ifEmpty { null })),
        message = stringResource(R.string.plan_note_saved),
        day = dayToShow(monday, today),
        actions,
        tab,
        // Its goals would be lost.
        isReady = read != null,
    ) { _, onEdited ->
        tab.header()
        HuginCard {
            FieldColumn {
                tab.scope?.invoke()
                PickField(stringResource(R.string.plan_week), weekRange(monday, today)) {
                    isPicking = true
                }
                PlanTextField(note, R.string.plan_note, isLong = true, lines = 3) {
                    typed = it
                    onEdited()
                }
            }
        }
        if (isPicking) {
            DayPicker(
                shown,
                last = null,
                onPick = {
                    shown = it
                    onEdited()
                },
                onClose = { isPicking = false },
            )
        }
    }
}

@Composable
private fun NoteScope(isWeek: Boolean, onPick: (Boolean) -> Unit) {
    Segments(
        listOf(false, true),
        isWeek,
        label = { stringResource(if (it) R.string.plan_whole_week else R.string.plan_one_day) },
        onPick,
        ground = Palette.ground,
    )
}
