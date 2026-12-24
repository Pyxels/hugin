package de.hugin.app.ui.habits

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.rememberTextMeasurer
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.duration
import de.hugin.app.ui.health.icon
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HabitDraft
import de.hugin.bridge.HabitIcon
import de.hugin.bridge.HabitKind
import de.hugin.bridge.HabitNumber
import de.hugin.bridge.HabitSource
import de.hugin.bridge.WorkoutType
import java.io.Serializable

/** What fills a habit, with the icon and the target a new one starts with. */
enum class Filler(
    @StringRes val label: Int,
    @DrawableRes val icon: Int,
    val habitIcon: HabitIcon,
    val number: HabitNumber? = null,
    val target: UInt = 0u,
) {
    Hand(R.string.habit_source_hand, R.drawable.ic_habits, HabitIcon.HEART),
    Steps(
        R.string.habit_source_steps,
        R.drawable.ic_steps,
        HabitIcon.STEPS,
        HabitNumber.STEPS_TARGET,
        8000u,
    ),
    Sleep(
        R.string.habit_source_sleep,
        R.drawable.ic_moon,
        HabitIcon.MOON,
        HabitNumber.SLEEP_TARGET,
        450u,
    ),
    Intensity(
        R.string.habit_source_intensity,
        R.drawable.ic_heart,
        HabitIcon.HEART,
        HabitNumber.INTENSITY_TARGET,
        30u,
    ),
    Floors(
        R.string.habit_source_floors,
        R.drawable.ic_floors,
        HabitIcon.STEPS,
        HabitNumber.COUNT_TARGET,
        10u,
    ),
    Workout(R.string.habit_source_workout, R.drawable.ic_run, HabitIcon.RUN),
}

/** What the form holds about the source; each one keeps its own target while others are tried. */
data class SourceChoice(
    val filler: Filler,
    val targets: Map<Filler, String>,
    /** Garmin's type, null for any. */
    val workoutType: String?,
    val hasMinimum: Boolean,
    val minutes: String,
) : Serializable {
    val source: HabitSource?
        get() =
            when (filler) {
                Filler.Hand -> null
                Filler.Steps -> HabitSource.Steps
                Filler.Sleep -> HabitSource.Sleep
                Filler.Intensity -> HabitSource.IntensityMinutes
                Filler.Floors -> HabitSource.Floors
                Filler.Workout ->
                    HabitSource.Workout(workoutType, if (hasMinimum) minutes.number() else null)
            }

    /** The core sets the type and the unit and takes only the target. */
    val kind: HabitKind
        get() =
            if (filler.number == null) HabitKind.YesNo
            else HabitKind.Count(targets.getValue(filler).number(), unit = "")
}

fun HabitDraft?.sourceChoice(): SourceChoice {
    val source = this?.source
    val workout = source as? HabitSource.Workout
    val filler =
        when (source) {
            null -> Filler.Hand
            is HabitSource.Steps -> Filler.Steps
            is HabitSource.Sleep -> Filler.Sleep
            is HabitSource.IntensityMinutes -> Filler.Intensity
            is HabitSource.Floors -> Filler.Floors
            is HabitSource.Workout -> Filler.Workout
        }
    val target =
        when (val kind = this?.kind) {
            is HabitKind.Count -> kind.target
            is HabitKind.Timed -> kind.minutes
            else -> null
        }
    return SourceChoice(
        filler,
        Filler.entries.associateWith {
            ((if (it == filler) target else null) ?: it.target).toString()
        },
        workout?.workoutType,
        hasMinimum = workout?.minutes != null,
        minutes = (workout?.minutes ?: 30u).toString(),
    )
}

/** Three tiles in a row, or two when a label does not fit then. */
@Composable
fun SourcePicker(selected: Filler, onPick: (Filler) -> Unit) {
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelLarge
    val labels = Filler.entries.map { stringResource(it.label) }
    val widest = labels.maxOf { measurer.measure(it, style).size.width }
    val needed = with(LocalDensity.current) { widest.toDp() } + Space.gap
    BoxWithConstraints {
        val perRow = if (needed * 3 + Space.tight * 2 <= maxWidth) 3 else 2
        Column(
            Modifier.selectableGroup(),
            verticalArrangement = Arrangement.spacedBy(Space.tight),
        ) {
            Filler.entries.chunked(perRow).forEach { fillers ->
                Row(horizontalArrangement = Arrangement.spacedBy(Space.tight)) {
                    fillers.forEach { SourceTile(it, it == selected) { onPick(it) } }
                }
            }
        }
    }
}

@Composable
private fun RowScope.SourceTile(filler: Filler, isSelected: Boolean, onPick: () -> Unit) {
    Column(
        Modifier.weight(1f)
            .clip(MaterialTheme.shapes.small)
            .background(if (isSelected) Palette.accent else Palette.ground)
            .selectable(isSelected, role = Role.RadioButton, onClick = onPick)
            .padding(vertical = Space.gap),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        Icon(
            painterResource(filler.icon),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = if (isSelected) Palette.onAccent else Palette.accent,
        )
        Text(
            stringResource(filler.label),
            color = if (isSelected) Palette.onAccent else Palette.text,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

/** What the source of [choice] needs to know. [workoutTypes] is null until they are read. */
@Composable
fun SourceFields(
    choice: SourceChoice,
    workoutTypes: List<WorkoutType>?,
    isNumberWrong: Boolean,
    onChange: (SourceChoice) -> Unit,
) {
    val filler = choice.filler
    if (filler == Filler.Workout) {
        Label(stringResource(R.string.habit_workout_type))
        WorkoutTypeField(choice.workoutType, workoutTypes) {
            onChange(choice.copy(workoutType = it))
        }
        Label(stringResource(R.string.habit_workout_length))
        Column {
            PillPicker(
                listOf(false, true),
                choice.hasMinimum,
                label = {
                    stringResource(
                        if (it) R.string.habit_workout_at_least
                        else R.string.habit_workout_any_length
                    )
                },
                onPick = { onChange(choice.copy(hasMinimum = it)) },
            )
            Appearing(choice.hasMinimum, above = Space.tight) {
                NumberField(
                    HabitNumber.WORKOUT_MINUTES,
                    choice.minutes,
                    stringResource(R.string.habit_minutes_unit),
                    onChange = { onChange(choice.copy(minutes = it)) },
                    isError = isNumberWrong,
                )
            }
        }
    }
    filler.number?.let { number ->
        val target = choice.targets.getValue(filler)
        Label(
            if (filler == Filler.Sleep)
                stringResource(R.string.timer_target, duration(target.number()))
            else stringResource(R.string.habit_target)
        )
        NumberField(
            number,
            target,
            suffix =
                if (filler == Filler.Sleep || filler == Filler.Intensity)
                    stringResource(R.string.habit_minutes_unit)
                else null,
            onChange = { onChange(choice.copy(targets = choice.targets + (filler to it))) },
            isError = isNumberWrong,
        )
    }
}

/** The switch for the imported days before today. */
@Composable
fun CountEarlierSwitch(isOn: Boolean, onChange: (Boolean) -> Unit) {
    SwitchRow(
        stringResource(R.string.habit_count_earlier),
        stringResource(R.string.habit_count_earlier_about),
        isOn,
        onChange,
    )
}

@Composable
private fun WorkoutTypeField(
    selected: String?,
    types: List<WorkoutType>?,
    onPick: (String?) -> Unit,
) {
    var picking by rememberSaveable { mutableStateOf(false) }
    Surface(
        { picking = true },
        Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.small,
        color = Palette.ground,
    ) {
        if (types == null) {
            Spacer(Modifier.height(Space.touchTarget))
        } else {
            WorkoutTypeRow(
                types.find { it.key == selected },
                Modifier.padding(horizontal = Space.card),
                R.drawable.ic_chevron_down,
            )
        }
    }
    if (picking && types != null) {
        WorkoutTypeSheet(selected, types, onPick, onClose = { picking = false })
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WorkoutTypeSheet(
    selected: String?,
    types: List<WorkoutType>,
    onPick: (String?) -> Unit,
    onClose: () -> Unit,
) {
    HuginSheet(onClose) {
        Text(
            stringResource(R.string.habit_workout_type),
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        Column(Modifier.selectableGroup()) {
            (listOf(null) + types).forEach { type ->
                val isSelected = type?.key == selected
                WorkoutTypeRow(
                    type,
                    Modifier.clip(MaterialTheme.shapes.small).selectable(
                        isSelected,
                        role = Role.RadioButton,
                    ) {
                        onPick(type?.key)
                        onClose()
                    },
                    if (isSelected) R.drawable.ic_done else null,
                )
            }
        }
    }
}

/** [type] is null for any. */
@Composable
private fun WorkoutTypeRow(type: WorkoutType?, modifier: Modifier, @DrawableRes mark: Int?) {
    Row(
        modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(type?.sport?.icon() ?: R.drawable.ic_pulse),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = Palette.accent,
        )
        Text(
            if (type == null) stringResource(R.string.habit_workout_any)
            else type.name ?: stringResource(R.string.activity),
            Modifier.weight(1f),
            style = MaterialTheme.typography.bodyLarge,
        )
        mark?.let {
            Icon(
                painterResource(it),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = Palette.muted,
            )
        }
    }
}
