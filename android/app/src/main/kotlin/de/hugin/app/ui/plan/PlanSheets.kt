package de.hugin.app.ui.plan

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.collapse
import androidx.compose.ui.semantics.expand
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.Loaded
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.AskingSheet
import de.hugin.app.ui.components.CalendarDay
import de.hugin.app.ui.components.CalendarMonth
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DayPicker
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.MonthCalendar
import de.hugin.app.ui.components.PillFlow
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.SheetWriter
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanCorrection
import de.hugin.bridge.PlanDateDraft
import de.hugin.bridge.PlanDateKind
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanPickedDays
import de.hugin.bridge.PlanTypicalWeek
import de.hugin.bridge.PlanWeekDraft
import de.hugin.bridge.PlanWeekSource
import de.hugin.bridge.PlanWeekState
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.PlanWorkoutLinks
import de.hugin.bridge.tapPlanDay
import java.time.LocalDate
import kotlinx.coroutines.delay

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
    var typicalWeek by rememberSaveable {
        mutableStateOf((start.source as? PlanWeekSource.Other)?.id)
    }
    var isUnfilled by rememberSaveable { mutableStateOf(start.source is PlanWeekSource.None) }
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
            source =
                when {
                    isUnfilled -> PlanWeekSource.None
                    typicalWeek == null -> PlanWeekSource.Usual
                    else -> PlanWeekSource.Other(typicalWeek!!)
                },
        )
    val numbers = listOf(minutes, climb, longest)
    fun save() {
        writer.error = numbers.problem()
        if (writer.error != null) return
        writer.writeAndClose { it.changePlan(PlanChange.SaveWeek(day, draft), LocalDate.now()) }
    }
    AskingSheet(
        hasInput = (draft != start || numbers.problem() != null) && !writer.isDone,
        onClose,
        writer.state,
        footer = {
            SheetButtons(
                writer.error,
                delete = R.string.plan_week_remove,
                onDelete = { removing = true },
                onSave = ::save,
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
                        if (isUnfilled) null
                        else
                            typicalWeeks.find {
                                if (typicalWeek == null) it.isUsual else it.id == typicalWeek
                            },
                        label = {
                            it?.draft?.name ?: stringResource(R.string.plan_typical_week_none)
                        },
                        onPick = {
                            isUnfilled = it == null
                            typicalWeek = it?.id?.takeIf { _ -> !it.isUsual }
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
    if (removing) {
        DeleteDialog(
            stringResource(R.string.plan_week_remove_question),
            onDelete = {
                writer.writeAndClose { it.changePlan(PlanChange.DeleteWeek(day), LocalDate.now()) }
            },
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
                        writer.writeAndClose {
                            it.changePlan(
                                PlanChange.SaveWorkout(id, start, draft),
                                LocalDate.now(),
                            )
                        }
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
                writer.correct(id, correction)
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
            onDelete = {
                writer.writeAndClose {
                    it.changePlan(PlanChange.DeleteWorkout(id), LocalDate.now())
                }
            },
            onClose = { deleting = false },
        )
    }
}

/** Changes or deletes the key date [id], or adds one on [day]. */
@Composable
fun DateSheet(core: Core, id: String?, day: LocalDate, onClose: () -> Unit) {
    val start =
        if (id == null)
            PlanDateDraft(
                "",
                day,
                day,
                PlanDateKind.RACE,
                note = null,
                sport = null,
                minutes = null,
                distance = null,
                climb = null,
            )
        else core.query(id) { it.planDate(id) }.start(onClose) ?: return
    // Those of a race, which is a workout too.
    val links =
        if (id == null) null else core.query(id) { it.planWorkoutLinks(id, LocalDate.now()) }?.value
    DateFields(core, id, start, links, onClose)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DateFields(
    core: Core,
    id: String?,
    start: PlanDateDraft,
    links: PlanWorkoutLinks?,
    onClose: () -> Unit,
) {
    val writer = rememberSheetWriter(core, onClose)
    var name by rememberSaveable { mutableStateOf(start.name) }
    var kind by rememberSaveable { mutableStateOf(start.kind) }
    var firstDay by rememberSaveable { mutableStateOf(start.firstDay) }
    var lastDay by rememberSaveable { mutableStateOf(start.lastDay) }
    var note by rememberSaveable { mutableStateOf(start.note.orEmpty()) }
    var isPicking by rememberSaveable { mutableStateOf(false) }
    var awaitsLast by rememberSaveable { mutableStateOf(false) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val minutes = rememberPlanNumber(PlanNumber.WORKOUT_MINUTES, start.minutes)
    val distance = rememberPlanNumber(PlanNumber.WORKOUT_DISTANCE, start.distance)
    val climb = rememberPlanNumber(PlanNumber.WORKOUT_CLIMB, start.climb)
    val numbers = listOf(minutes, distance, climb)
    val draft =
        PlanDateDraft(
            name,
            firstDay,
            lastDay,
            kind,
            note.ifEmpty { null },
            start.sport,
            minutes.value,
            distance.value,
            climb.value,
        )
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
                        writer.writeAndClose {
                            it.changePlan(PlanChange.SaveDate(id, draft), LocalDate.now())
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
        if (id != null && links != null) {
            DoneFields(links) { correction ->
                writer.error = null
                writer.correct(id, correction)
            }
        }
        val days = PlanPickedDays(firstDay, lastDay, awaitsLast)
        val calendar = remember { BringIntoViewRequester() }
        LaunchedEffect(isPicking) {
            if (!isPicking) return@LaunchedEffect
            // Once it is open.
            delay(SETTLE_MILLIS)
            calendar.bringIntoView()
        }
        // The calendar opens and closes with its space, so both are one row of the sheet. The
        // second tap of a double one would start the days anew.
        Column(
            Modifier.bringIntoViewRequester(calendar)
                .ignoringTapsAfter(isPicking to days, SETTLE_MILLIS)
        ) {
            DaysRow(days, isPicking) {
                isPicking = !isPicking
                awaitsLast = false
            }
            Appearing(isPicking, above = Space.gap) {
                DaysCalendar(days) {
                    val picked = tapPlanDay(days, it)
                    firstDay = picked.first
                    lastDay = picked.last
                    awaitsLast = picked.awaitsLast
                }
            }
        }
        Appearing(kind == PlanDateKind.RACE) {
            Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                numbers.forEach { PlanNumberField(it, writer.error) { writer.error = null } }
            }
        }
        PlanTextField(note, R.string.plan_note, isLong = true) { note = it }
    }
    if (deleting && id != null) {
        DeleteDialog(
            stringResource(R.string.plan_date_delete_question, start.name),
            onDelete = {
                writer.writeAndClose { it.changePlan(PlanChange.DeleteDate(id), LocalDate.now()) }
            },
            onClose = { deleting = false },
        )
    }
}

/** The sheet stays open. */
private fun SheetWriter.correct(id: String, correction: PlanCorrection) =
    write({ it.changePlan(PlanChange.CorrectWorkout(id, correction), LocalDate.now()) }) { false }

/** Opens and closes the calendar to pick the [days] in. */
@Composable
private fun DaysRow(days: PlanPickedDays, isOpen: Boolean, onClick: () -> Unit) {
    val text =
        if (days.first == days.last) days.first.withWeekday()
        else stringResource(R.string.plan_range, days.first.withWeekday(), days.last.withWeekday())
    // The one of the sheet, not of the screen under it.
    val focus = LocalFocusManager.current
    val toggle = {
        // The keyboard would cover the calendar.
        focus.clearFocus()
        onClick()
    }
    val toggleAloud = {
        toggle()
        true
    }
    Row(
        Modifier.fillMaxWidth()
            // A rounder one would cut the first letter.
            .clip(RoundedCornerShape(Radius.barEnd))
            .clickable(role = Role.Button, onClick = toggle)
            .semantics {
                if (isOpen) collapse(action = toggleAloud) else expand(action = toggleAloud)
            }
            .heightIn(min = Space.touchTarget),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Label(stringResource(R.string.plan_days))
            Text(text, style = MaterialTheme.typography.bodyLarge)
        }
        Icon(
            painterResource(R.drawable.ic_chevron_down),
            contentDescription = null,
            Modifier.size(IconSize.small).rotate(if (isOpen) 180f else 0f),
            tint = Palette.muted,
        )
    }
}

/** Both days are filled, and those in between pale. */
@Composable
private fun DaysCalendar(days: PlanPickedDays, onTap: (LocalDate) -> Unit) {
    MonthCalendar(
        days.first,
        LocalDate.now(),
        onTap,
        // Below, for no day to move while the days are tapped.
        legend = {
            Text(
                // It names the day for every tap to be read out, also one that starts anew.
                if (days.awaitsLast)
                    stringResource(R.string.plan_pick_last, days.first.withWeekday())
                else stringResource(R.string.plan_pick_first),
                Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                color = Palette.muted,
                style = MaterialTheme.typography.titleSmall,
            )
        },
        last = LastDay,
    ) { month ->
        CalendarMonth(
            List(month.lengthOfMonth()) {
                val day = month.atDay(it + 1)
                val isEnd = day == days.first || day == days.last
                val label =
                    when {
                        day !in days.first..days.last -> null
                        days.first == days.last -> R.string.plan_only_day
                        day == days.first -> R.string.plan_first_day
                        day == days.last -> R.string.plan_last_day
                        else -> R.string.plan_day_between
                    }
                CalendarDay(
                    label?.let { stringResource(it) }.orEmpty(),
                    if (isEnd) Palette.onAccent else Palette.text,
                    isEnabled = true,
                ) {
                    if (label != null) drawCircle(if (isEnd) Palette.accent else Palette.accentSoft)
                }
            }
        )
    }
}

@Composable
private fun DayButton(day: LocalDate, isError: Boolean, onClick: () -> Unit) {
    val color = if (isError) Palette.error else Palette.accent
    TextButton(onClick, colors = ButtonDefaults.textButtonColors(contentColor = color)) {
        Text(day.withWeekday())
    }
}
