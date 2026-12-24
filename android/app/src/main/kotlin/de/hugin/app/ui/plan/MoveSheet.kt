package de.hugin.app.ui.plan

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.rememberSheetCloser
import de.hugin.app.ui.duration
import de.hugin.app.ui.long
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanMoveDay
import de.hugin.bridge.PlanObjection
import java.time.LocalDateTime

/** The days the workout [id] can go to, the one that fits first chosen. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MoveSheet(
    core: Core,
    id: String,
    now: LocalDateTime,
    changes: PlanChanges,
    onClose: () -> Unit,
) {
    val today = now.toLocalDate()
    val start =
        core
            .query(id) { hugin ->
                hugin.planWorkout(id, today)?.let { it to hugin.planMoveDays(id, now) }
            }
            .start(onClose) ?: return
    val (workout, days) = start
    val closer = rememberSheetCloser(onClose)
    val proposed = days.find { it.isProposed } ?: days.firstOrNull()
    var picked by rememberSaveable { mutableStateOf(proposed?.column?.day) }
    val chosen = days.find { it.column.day == picked }
    val moved = stringResource(R.string.plan_made_moved, workout.title())
    HuginSheet(
        onClose,
        closer.state,
        footer = {
            if (chosen == null) return@HuginSheet
            val day = chosen.column.day
            MainButton(
                stringResource(R.string.plan_move_to, day.dayOfWeek.long()),
                {
                    closer.close {
                        changes.make(PlanChange.MoveWorkout(id, day), moved)
                    }
                },
                Modifier.padding(
                    start = Space.screen,
                    end = Space.screen,
                    top = Space.gap,
                    bottom = Space.screen,
                ),
                enabled = !changes.isWriting,
            )
        },
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            Column(Modifier.weight(1f)) {
                SheetTitle(stringResource(R.string.plan_move_question))
                val now = stringResource(R.string.plan_now_on, workout.draft.day.dayOfWeek.long())
                val name = workout.title()
                val minutes = workout.draft.minutes?.let { duration(it) }
                About(listOfNotNull(name, minutes, now).joinToString())
            }
            RoundButton(
                R.drawable.ic_close,
                stringResource(R.string.cancel),
                { closer.close {} },
                color = Palette.ground,
            )
        }
        if (days.isEmpty()) NoneText(stringResource(R.string.plan_move_none))
        Column(Modifier.selectableGroup()) {
            days.forEach { MoveRow(it, it == chosen) { picked = it.column.day } }
        }
        chosen?.let { Fits(it) }
    }
}

@Composable
private fun MoveRow(day: PlanMoveDay, isChosen: Boolean, onPick: () -> Unit) {
    val column = day.column
    val shape = MaterialTheme.shapes.small
    Row(
        Modifier.fillMaxWidth()
            .clip(shape)
            .background(if (isChosen) Palette.ground else Color.Transparent)
            .border(ChartMark.line, if (isChosen) Palette.accent else Color.Transparent, shape)
            .selectable(isChosen, role = Role.RadioButton, onClick = onPick)
            .heightIn(min = Space.addButton)
            .padding(horizontal = Space.card, vertical = Space.gap),
        horizontalArrangement = Arrangement.spacedBy(Space.card),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column {
            Text(column.day.dayOfWeek.short(), style = MaterialTheme.typography.labelLarge)
            Caption(column.day.dayOfMonth.toString())
        }
        val what =
            column.timeOff
                ?: column.parts
                    .map {
                        column.race?.takeIf { _ -> it.isRace }
                            ?: stringResource(workoutTitle(it.kind, it.isHard, it.isLong))
                    }
                    .ifEmpty { listOf(stringResource(R.string.plan_rest)) }
                    .joinToString()
        val size =
            if (day.isNextWeek) stringResource(R.string.plan_next_week)
            else column.minutes?.let { duration(it) }
        Column(Modifier.weight(1f)) {
            Text(what, style = MaterialTheme.typography.bodyLarge)
            if (isLargeFont()) size?.let { About(it) }
        }
        if (!isLargeFont()) size?.let { About(it) }
        if (isChosen) {
            CircleIcon(
                R.drawable.ic_check,
                IconSize.circle,
                color = Palette.accent,
                tint = Palette.onAccent,
            )
        }
    }
}

/** What the day then has, and what speaks against it. */
@Composable
private fun Fits(day: PlanMoveDay) {
    val objection = day.objection
    val weekday = day.column.day.dayOfWeek.long()
    val count = day.workouts.toInt()
    val words =
        listOf(
            stringResource(
                when (objection) {
                    null -> R.string.plan_fits
                    PlanObjection.TIME_OFF -> R.string.plan_objection_time_off
                    PlanObjection.RACE -> R.string.plan_objection_race
                    PlanObjection.NEXT_TO_HARD -> R.string.plan_objection_hard
                    PlanObjection.LONG_DAY -> R.string.plan_objection_long
                    PlanObjection.NEXT_TO_LONG -> R.string.plan_objection_next_to_long
                    PlanObjection.ON_FOOT -> R.string.plan_objection_foot
                }
            ),
            pluralStringResource(R.plurals.plan_then_has, count, weekday, count),
            stringResource(
                if (day.isNextWeek) R.string.plan_hours_change else R.string.plan_hours_stay
            ),
        )
    Row(
        Modifier.fillMaxWidth()
            .background(Palette.ground, MaterialTheme.shapes.small)
            .padding(Space.card)
            .semantics { liveRegion = LiveRegionMode.Polite },
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CircleIcon(
            if (objection == null) R.drawable.ic_check else R.drawable.ic_arrow_up,
            IconSize.circle,
            if (objection == null) Palette.signalGreen else Palette.signalAmber,
            Palette.surface,
        )
        Text(words.joinToString(" "), style = MaterialTheme.typography.titleSmall)
    }
}
