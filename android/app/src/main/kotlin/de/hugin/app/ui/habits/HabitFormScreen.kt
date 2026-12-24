package de.hugin.app.ui.habits

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.ScrollToProblem
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.WeekdayPicker
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.HabitDraft
import de.hugin.bridge.HabitForm
import de.hugin.bridge.HabitGoal
import de.hugin.bridge.HabitIcon
import de.hugin.bridge.HabitKind
import de.hugin.bridge.HabitNumber
import de.hugin.bridge.HabitSchedule
import de.hugin.bridge.HabitSource
import java.time.LocalDate
import kotlinx.coroutines.launch

private enum class Type(val label: Int) {
    YesNo(R.string.habit_type_yes_no),
    Count(R.string.habit_type_count),
    Timed(R.string.habit_type_timed),
    Avoid(R.string.habit_type_avoid),
}

private enum class GoalType(val label: Int) {
    FreeDays(R.string.avoid_goal_pick_free_days),
    AtMost(R.string.avoid_goal_pick_at_most),
}

private enum class Rhythm(val label: Int) {
    Daily(R.string.habit_schedule_daily),
    Weekdays(R.string.habit_schedule_weekdays),
    TimesAWeek(R.string.habit_schedule_times),
    EveryDays(R.string.habit_schedule_interval),
}

/** Creates a habit, or changes, archives or deletes the one with [id]. */
@Composable
fun HabitFormScreen(
    core: Core,
    garmin: Garmin,
    id: String?,
    today: LocalDate,
    onBack: () -> Unit,
    onOpenGarmin: () -> Unit,
    onDeleted: () -> Unit,
) {
    val habit =
        if (id == null) null
        else (core.query(id, today) { it.habitForm(id, today) } ?: return).value ?: return
    val state = garmin.state.collectAsStateWithLifecycle().value ?: return
    Form(core, state.expiresOn != null, id, habit, today, onBack, onOpenGarmin, onDeleted)
}

/** [habit] is null for a new one. */
@Composable
private fun Form(
    core: Core,
    hasGarminKey: Boolean,
    id: String?,
    habit: HabitForm?,
    today: LocalDate,
    onBack: () -> Unit,
    onOpenGarmin: () -> Unit,
    onDeleted: () -> Unit,
) {
    val draft = habit?.draft
    var name by rememberSaveable { mutableStateOf(draft?.name.orEmpty()) }
    var icon by rememberSaveable { mutableStateOf(draft?.icon ?: Filler.Hand.habitIcon) }
    var isIconChosen by rememberSaveable { mutableStateOf(draft != null) }

    var choice by rememberSaveable { mutableStateOf(draft.sourceChoice()) }
    var countEarlier by rememberSaveable { mutableStateOf(true) }
    // The type the habit has may no longer be among the imported ones.
    val savedType = (draft?.source as? HabitSource.Workout)?.workoutType
    val workoutTypes = core.query(savedType) { it.workoutTypes(savedType) }?.value

    val kind = draft?.kind
    var type by rememberSaveable { mutableStateOf(kind.type()) }
    val count = kind as? HabitKind.Count
    var target by rememberSaveable { mutableStateOf((count?.target ?: 10u).toString()) }
    var unit by rememberSaveable { mutableStateOf(count?.unit.orEmpty()) }
    var minutes by rememberSaveable {
        mutableStateOf(((kind as? HabitKind.Timed)?.minutes ?: 20u).toString())
    }

    val goal = (kind as? HabitKind.Avoid)?.goal
    var goalType by rememberSaveable {
        mutableStateOf(if (goal is HabitGoal.AtMost) GoalType.AtMost else GoalType.FreeDays)
    }
    var freeDays by rememberSaveable {
        mutableStateOf(((goal as? HabitGoal.FreeDays)?.days ?: 5u).toString())
    }
    var atMost by rememberSaveable {
        mutableStateOf(((goal as? HabitGoal.AtMost)?.times ?: 3u).toString())
    }
    val isAvoided = choice.filler == Filler.Hand && type == Type.Avoid

    val schedule = draft?.schedule
    var rhythm by rememberSaveable { mutableStateOf(schedule.rhythm()) }
    var weekdays by rememberSaveable {
        mutableStateOf((schedule as? HabitSchedule.Weekdays)?.days ?: WorkingDays)
    }
    var times by rememberSaveable {
        mutableStateOf(((schedule as? HabitSchedule.TimesAWeek)?.times ?: 3u).toString())
    }
    var interval by rememberSaveable {
        mutableStateOf(((schedule as? HabitSchedule.EveryDays)?.days ?: 2u).toString())
    }

    var error by remember { mutableStateOf<BridgeException?>(null) }
    val isTargetWrong = error is BridgeException.HabitNumberOutOfRange
    val isScheduleWrong = error is BridgeException.HabitScheduleOutOfRange
    var saving by remember { mutableStateOf(false) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    fun pick(filler: Filler) {
        // The icon follows the source until the user chooses one.
        if (!isIconChosen) icon = filler.habitIcon
        choice = choice.copy(filler = filler)
        error = null
    }

    // What was chosen without a key is taken once the user comes back with one.
    var waitingForKey by rememberSaveable { mutableStateOf<Filler?>(null) }
    LaunchedEffect(Unit) {
        if (hasGarminKey) waitingForKey?.let(::pick)
        waitingForKey = null
    }

    fun save() {
        if (saving) return
        saving = true
        val next =
            HabitDraft(
                name = name,
                icon = icon,
                kind =
                    when {
                        choice.filler != Filler.Hand -> choice.kind
                        type == Type.Count -> HabitKind.Count(target.number(), unit)
                        type == Type.Timed -> HabitKind.Timed(minutes.number())
                        type == Type.Avoid ->
                            HabitKind.Avoid(
                                when (goalType) {
                                    GoalType.FreeDays -> HabitGoal.FreeDays(freeDays.number())
                                    GoalType.AtMost -> HabitGoal.AtMost(atMost.number())
                                }
                            )
                        else -> HabitKind.YesNo
                    },
                schedule =
                    when (rhythm) {
                        Rhythm.Daily -> HabitSchedule.Daily
                        Rhythm.Weekdays -> HabitSchedule.Weekdays(weekdays)
                        Rhythm.TimesAWeek -> HabitSchedule.TimesAWeek(times.number())
                        Rhythm.EveryDays -> HabitSchedule.EveryDays(interval.number())
                    },
                source = choice.source,
            )
        scope.launch {
            try {
                core.write {
                    if (id == null) it.createHabit(next, countEarlier, today)
                    else it.updateHabit(id, next, today)
                }
                onBack()
            } catch (e: BridgeException) {
                error = e
                saving = false
            }
        }
    }

    val scroll = rememberScrollState()
    ScrollToProblem(error, scroll)

    val input =
        listOf(
            name,
            icon,
            choice,
            countEarlier,
            type,
            target,
            unit,
            minutes,
            goalType,
            freeDays,
            atMost,
            rhythm,
            weekdays.toSet(),
            times,
            interval,
        )
    val initial = rememberSaveable { input }
    val back = askingBack(input != initial, onBack)
    var archiving by rememberSaveable { mutableStateOf(false) }
    val archive = {
        if (id != null) {
            core.send {
                if (habit?.archived == true) it.restoreHabit(id, today)
                else it.archiveHabit(id, today)
            }
            onBack()
        }
    }
    val goalFields =
        @Composable {
            GoalFields(
                goalType,
                number = if (goalType == GoalType.FreeDays) freeDays else atMost,
                onPick = {
                    goalType = it
                    error = null
                },
                onChange = {
                    if (goalType == GoalType.FreeDays) freeDays = it else atMost = it
                    error = null
                },
                isError = isTargetWrong,
            )
        }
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
                stringResource(if (id == null) R.string.habit_new else R.string.habit_edit),
                back,
            )
            HuginCard {
                Field(
                    name,
                    stringResource(R.string.habit_name),
                    onChange = {
                        name = it
                        error = null
                    },
                    KeyboardCapitalization.Sentences,
                    isError = error is BridgeException.HabitNameMissing,
                )
                Label(stringResource(R.string.habit_icon))
                IconPicker(
                    icon,
                    onPick = {
                        icon = it
                        isIconChosen = true
                    },
                )
            }
            Column {
                if (goal != null) HuginCard { goalFields() }
                else
                    HuginCard {
                        Label(stringResource(R.string.habit_source))
                        Caption(
                            stringResource(
                                if (hasGarminKey) R.string.habit_source_garmin
                                else R.string.habit_source_needs_key
                            )
                        )
                        Column {
                            SourcePicker(
                                choice.filler,
                                onPick = {
                                    if (hasGarminKey || it == Filler.Hand || it == choice.filler) {
                                        pick(it)
                                    } else {
                                        waitingForKey = it
                                        onOpenGarmin()
                                    }
                                },
                            )
                            Appearing(choice, above = Space.tight, id = { it.filler }) { shown ->
                                if (shown.filler == Filler.Hand) {
                                    Label(stringResource(R.string.habit_type))
                                    Column {
                                        PillPicker(
                                            // One to avoid stays one, and no other becomes one.
                                            if (id == null) Type.entries
                                            else Type.entries - Type.Avoid,
                                            type,
                                            label = { stringResource(it.label) },
                                            onPick = {
                                                type = it
                                                error = null
                                            },
                                        )
                                        Appearing(
                                            type.takeIf { it != Type.YesNo },
                                            above = Space.tight,
                                            id = { it },
                                        ) {
                                            when (it) {
                                                Type.YesNo -> {}
                                                Type.Avoid -> goalFields()
                                                Type.Count -> {
                                                    Label(stringResource(R.string.habit_target))
                                                    NumberField(
                                                        HabitNumber.COUNT_TARGET,
                                                        target,
                                                        suffix = null,
                                                        onChange = {
                                                            target = it
                                                            error = null
                                                        },
                                                        isError = isTargetWrong,
                                                    )
                                                    Field(
                                                        unit,
                                                        stringResource(R.string.habit_unit),
                                                        onChange = {
                                                            unit = it
                                                            error = null
                                                        },
                                                        KeyboardCapitalization.None,
                                                        isError =
                                                            error
                                                                is BridgeException.HabitUnitMissing,
                                                    )
                                                }
                                                Type.Timed -> {
                                                    Label(stringResource(R.string.habit_target))
                                                    NumberField(
                                                        HabitNumber.MINUTES_TARGET,
                                                        minutes,
                                                        stringResource(R.string.habit_minutes_unit),
                                                        onChange = {
                                                            minutes = it
                                                            error = null
                                                        },
                                                        isError = isTargetWrong,
                                                    )
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    SourceFields(
                                        shown,
                                        workoutTypes,
                                        isTargetWrong,
                                        onChange = {
                                            choice = it
                                            error = null
                                        },
                                    )
                                    if (id == null)
                                        CountEarlierSwitch(countEarlier) { countEarlier = it }
                                }
                            }
                        }
                    }
                Appearing(!isAvoided, above = Space.gap) {
                    HuginCard {
                        Label(stringResource(R.string.habit_schedule))
                        Column {
                            PillPicker(
                                Rhythm.entries,
                                rhythm,
                                label = { stringResource(it.label) },
                                onPick = {
                                    rhythm = it
                                    error = null
                                },
                            )
                            Appearing(
                                rhythm.takeIf { it != Rhythm.Daily },
                                above = Space.tight,
                                id = { it },
                            ) {
                                when (it) {
                                    Rhythm.Daily -> {}
                                    Rhythm.Weekdays ->
                                        WeekdayPicker(
                                            weekdays,
                                            onToggle = {
                                                weekdays =
                                                    if (it in weekdays) weekdays - it
                                                    else weekdays + it
                                                error = null
                                            },
                                            isError = error is BridgeException.HabitNoWeekday,
                                        )
                                    Rhythm.TimesAWeek ->
                                        NumberField(
                                            HabitNumber.TIMES_A_WEEK,
                                            times,
                                            stringResource(R.string.habit_times_unit),
                                            onChange = {
                                                times = it
                                                error = null
                                            },
                                            isError = isScheduleWrong,
                                        )
                                    Rhythm.EveryDays ->
                                        NumberField(
                                            HabitNumber.EVERY_DAYS,
                                            interval,
                                            stringResource(R.string.habit_interval_unit),
                                            onChange = {
                                                interval = it
                                                error = null
                                            },
                                            isError = isScheduleWrong,
                                        )
                                }
                            }
                        }
                    }
                }
            }
            if (id != null) {
                Text(
                    stringResource(
                        if (isAvoided) R.string.avoid_changes_from_monday
                        else R.string.habit_changes_from_today
                    ),
                    Modifier.padding(horizontal = Space.tight),
                    color = Palette.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            error?.let {
                ErrorText(it.text(), Modifier.padding(horizontal = Space.tight))
            }
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                if (id != null && habit != null) DeleteButton { deleting = true }
                Button(::save, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                    Text(stringResource(R.string.save))
                }
            }
            if (id != null && habit != null) {
                OutlinedButton(
                    { if (input != initial) archiving = true else archive() },
                    Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                ) {
                    Text(
                        stringResource(
                            if (habit.archived) R.string.habit_restore else R.string.habit_archive
                        )
                    )
                }
            }
        }
    }
    if (archiving) {
        DeleteDialog(
            stringResource(R.string.discard_question),
            onDelete = archive,
            onClose = { archiving = false },
            action = stringResource(R.string.discard),
        )
    }
    if (deleting && id != null && draft != null) {
        DeleteDialog(
            stringResource(R.string.habit_delete_question, draft.name),
            onDelete = {
                core.send { it.deleteHabit(id) }
                onDeleted()
            },
            onClose = { deleting = false },
        )
    }
}

private fun HabitKind?.type() =
    when (this) {
        null,
        is HabitKind.YesNo -> Type.YesNo
        is HabitKind.Count -> Type.Count
        is HabitKind.Timed -> Type.Timed
        is HabitKind.Avoid -> Type.Avoid
    }

private fun HabitSchedule?.rhythm() =
    when (this) {
        null,
        is HabitSchedule.Daily -> Rhythm.Daily
        is HabitSchedule.Weekdays -> Rhythm.Weekdays
        is HabitSchedule.TimesAWeek -> Rhythm.TimesAWeek
        is HabitSchedule.EveryDays -> Rhythm.EveryDays
    }

/** What a week of a habit to avoid has to keep to. */
@Composable
private fun GoalFields(
    type: GoalType,
    number: String,
    onPick: (GoalType) -> Unit,
    onChange: (String) -> Unit,
    isError: Boolean,
) {
    val isFreeDays = type == GoalType.FreeDays
    Caption(stringResource(R.string.avoid_about))
    Label(stringResource(R.string.avoid_goal))
    PillPicker(GoalType.entries, type, label = { stringResource(it.label) }, onPick = onPick)
    NumberField(
        if (isFreeDays) HabitNumber.FREE_DAYS else HabitNumber.AT_MOST,
        number,
        stringResource(
            if (isFreeDays) R.string.avoid_free_days_unit else R.string.habit_times_unit
        ),
        onChange,
        isError = isError,
    )
}

@Composable
private fun Field(
    value: String,
    label: String,
    onChange: (String) -> Unit,
    capitalization: KeyboardCapitalization,
    isError: Boolean,
) {
    OutlinedTextField(
        value,
        onChange,
        Modifier.fillMaxWidth(),
        label = { Text(label) },
        isError = isError,
        singleLine = true,
        keyboardOptions =
            KeyboardOptions(capitalization = capitalization, imeAction = ImeAction.Done),
        shape = MaterialTheme.shapes.small,
    )
}

private const val ICONS_PER_ROW = 6
private const val ICONS_PER_NARROW_ROW = 4

@Composable
private fun IconPicker(selected: HabitIcon, onPick: (HabitIcon) -> Unit) {
    BoxWithConstraints {
        val perRow =
            if (maxWidth >= Space.touchTarget * ICONS_PER_ROW) ICONS_PER_ROW
            else ICONS_PER_NARROW_ROW
        Column(Modifier.selectableGroup()) {
            HabitIcon.entries.chunked(perRow).forEach { icons ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    icons.forEach { IconChoice(it, it == selected) { onPick(it) } }
                }
            }
        }
    }
}

@Composable
private fun IconChoice(icon: HabitIcon, isSelected: Boolean, onPick: () -> Unit) {
    Box(
        Modifier.size(Space.touchTarget)
            .clip(CircleShape)
            .background(if (isSelected) Palette.accent else Palette.surface)
            .selectable(isSelected, role = Role.RadioButton, onClick = onPick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painterResource(icon.drawable),
            stringResource(icon.label),
            Modifier.size(IconSize.large),
            tint = if (isSelected) Palette.onAccent else Palette.muted,
        )
    }
}
