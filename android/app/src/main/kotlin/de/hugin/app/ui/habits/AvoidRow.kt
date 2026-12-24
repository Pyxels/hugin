package de.hugin.app.ui.habits

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Dp
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.AvoidState
import de.hugin.bridge.AvoidWeek
import de.hugin.bridge.HabitGoal
import de.hugin.bridge.HabitToAvoid
import java.time.LocalDate

const val MARK_CORNER = 0.25f

/** Of what happened, so that it is told from the round marks also without its colour. */
val MarkShape = RoundedCornerShape((MARK_CORNER * 100).toInt())

/** A habit to avoid on [day]: its mark, its week and how long it has not happened. */
@Composable
fun AvoidRow(
    habit: HabitToAvoid,
    day: LocalDate,
    canMark: Boolean,
    controls: TimerControls,
    nameStyle: TextStyle,
    markSize: Dp,
    spacing: Dp,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier,
        horizontalArrangement = Arrangement.spacedBy(spacing),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        MarkButton(habit.name, habit.state, canMark, markSize) {
            controls.mark(habit.id, day, habit.state)
        }
        StartAndEnd(
            Modifier.weight(1f),
            end = {
                Column(
                    Modifier.padding(start = Space.tight, top = Space.tight, bottom = Space.tight),
                    horizontalAlignment = Alignment.End,
                ) {
                    HabitDots(habit.dots, isAvoided = true)
                    Text(
                        habit.streak.text(),
                        Modifier.padding(top = Space.tight),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            },
        ) {
            Text(habit.name, style = nameStyle)
            Caption(
                if (habit.skipped) stringResource(R.string.habit_state_skipped)
                else habit.state.week.text()
            )
            habit.state.sinceText()?.let { Caption(it) }
        }
    }
}

/** Marks that it happened: with free days once or not at all, else once more with each tap. */
@Composable
fun MarkButton(
    name: String,
    state: AvoidState,
    enabled: Boolean,
    size: Dp = IconSize.circle,
    onMark: () -> Unit,
) {
    Box(
        Modifier.sizeIn(Space.touchTarget, Space.touchTarget)
            .clip(MaterialTheme.shapes.small)
            .clickable(enabled, onClick = onMark)
            .markSemantics(name, state),
        contentAlignment = Alignment.Center,
    ) {
        Mark(state, enabled, size)
    }
}

/** What a tap on the mark does, and how often it happened. */
@Composable
fun Modifier.markSemantics(name: String, state: AvoidState): Modifier {
    val action =
        when {
            state.goal is HabitGoal.AtMost -> R.string.habit_add_one
            state.times > 0u -> R.string.avoid_unmark
            else -> R.string.avoid_mark
        }
    val description = stringResource(action, name)
    val times = state.times.toInt()
    val timesText = pluralStringResource(R.plurals.avoid_times, times, times)
    return clearAndSetSemantics {
        role = Role.Button
        contentDescription = description
        stateDescription = timesText
    }
}

@Composable
fun Mark(state: AvoidState, enabled: Boolean, size: Dp) {
    val isMarked = state.times > 0u
    val color = if (enabled) Palette.outline else Palette.track
    Box(
        Modifier.sizeIn(size, size)
            .then(
                if (isMarked) Modifier.background(Palette.muted, MarkShape)
                else Modifier.border(ChartMark.line, color, MarkShape)
            )
            .padding(horizontal = ChartMark.dotGap),
        contentAlignment = Alignment.Center,
    ) {
        if (state.goal !is HabitGoal.AtMost) return@Box
        if (isMarked) {
            Text(
                stringResource(R.string.health_number, state.times.toInt()),
                color = Palette.surface,
                style = MaterialTheme.typography.labelLarge,
            )
        } else {
            Icon(
                painterResource(R.drawable.ic_plus),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = color,
            )
        }
    }
}

/** 3 free days, 1 more can go; 2 of 5 free days possible; or 2 of at most 3 */
@Composable
fun AvoidWeek.text(): String =
    when (this) {
        is AvoidWeek.Free -> {
            val free = pluralStringResource(R.plurals.avoid_free_days, days.toInt(), days.toInt())
            when (val spare = spare?.toInt()) {
                null -> free
                0 -> stringResource(R.string.avoid_spare_none, free)
                else -> pluralStringResource(R.plurals.avoid_spare, spare, free, spare)
            }
        }
        is AvoidWeek.Short ->
            pluralStringResource(
                if (over) R.plurals.avoid_short_over else R.plurals.avoid_short,
                goal.toInt(),
                days.toInt(),
                goal.toInt(),
            )
        is AvoidWeek.Times ->
            stringResource(R.string.avoid_week_times, times.toInt(), limit.toInt())
    }

/** 12 days since the last time; null if it never happened. */
@Composable
fun AvoidState.sinceText(): String? =
    when (val days = daysSince?.toInt()) {
        null -> null
        0 -> stringResource(R.string.avoid_since_today)
        else -> pluralStringResource(R.plurals.avoid_days_since, days, days)
    }

@Composable
fun HabitGoal.text(): String =
    when (this) {
        is HabitGoal.FreeDays ->
            pluralStringResource(R.plurals.avoid_goal_free_days, days.toInt(), days.toInt())
        is HabitGoal.AtMost ->
            pluralStringResource(R.plurals.avoid_goal_at_most, times.toInt(), times.toInt())
    }
