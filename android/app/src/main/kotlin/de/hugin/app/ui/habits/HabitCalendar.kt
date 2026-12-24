package de.hugin.app.ui.habits

import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.CalendarDay
import de.hugin.app.ui.components.CalendarMonth
import de.hugin.app.ui.components.LegendItem
import de.hugin.app.ui.components.MonthCalendar
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HabitDayState
import java.time.LocalDate

private const val DASHES = 10

private val StatesToDo =
    listOf(
        HabitDayState.DONE,
        HabitDayState.PARTLY_DONE,
        HabitDayState.OPEN,
        HabitDayState.MISSED,
        HabitDayState.SKIPPED,
        HabitDayState.NOT_DUE,
    )

private val StatesToAvoid =
    listOf(HabitDayState.HAPPENED, HabitDayState.FREE, HabitDayState.SKIPPED)

/** The months of a habit up to the one of [today], opened at the one of [selected]. */
@Composable
fun HabitCalendar(
    core: Core,
    id: String,
    selected: LocalDate,
    today: LocalDate,
    isAvoided: Boolean,
    onPick: (LocalDate) -> Unit,
) {
    MonthCalendar(
        selected,
        today,
        onPick,
        legend = { Legend(if (isAvoided) StatesToAvoid else StatesToDo) },
    ) { month ->
        val first = month.atDay(1)
        val days = core.query(id, first, today) { it.habitMonth(id, first, today) }?.value
        // Until it is read it looks like a day to come.
        CalendarMonth(
            List(month.lengthOfMonth()) {
                (days?.getOrNull(it)?.state ?: HabitDayState.FUTURE).day()
            }
        )
    }
}

@Composable
private fun HabitDayState.day() =
    CalendarDay(
        stringResource(label),
        color =
            when (this) {
                HabitDayState.DONE,
                HabitDayState.HAPPENED -> Palette.onAccent
                HabitDayState.FUTURE,
                HabitDayState.NOT_COUNTED -> Palette.muted
                else -> Palette.text
            },
        isEnabled = this != HabitDayState.FUTURE,
    ) {
        mark(this@day)
    }

@Composable
private fun Legend(states: List<HabitDayState>) {
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        states.forEach { state ->
            LegendItem(stringResource(state.label)) {
                Canvas(Modifier.size(IconSize.small)) { mark(state) }
            }
        }
    }
}

@get:StringRes
private val HabitDayState.label: Int
    get() =
        when (this) {
            HabitDayState.DONE -> R.string.habit_state_done
            HabitDayState.PARTLY_DONE -> R.string.habit_state_partly_done
            HabitDayState.OPEN -> R.string.habit_state_open
            HabitDayState.MISSED -> R.string.habit_state_missed
            HabitDayState.SKIPPED -> R.string.habit_state_skipped
            HabitDayState.NOT_DUE -> R.string.habit_state_not_due
            HabitDayState.FUTURE -> R.string.habit_state_future
            HabitDayState.HAPPENED -> R.string.habit_state_happened
            HabitDayState.FREE -> R.string.habit_state_free
            HabitDayState.NOT_COUNTED -> R.string.habit_state_not_counted
        }

/**
 * Tells the states apart by shape: disc, half ring, ring, dashed ring, crossed disc, pale disc,
 * square.
 */
private fun DrawScope.mark(state: HabitDayState) {
    val line = ChartMark.line.toPx()
    val outlineRadius = (size.width - line) / 2
    when (state) {
        HabitDayState.DONE -> drawCircle(Palette.accent)
        HabitDayState.PARTLY_DONE -> {
            val width = size.width * (ChartMark.ringLine / ChartMark.ring)
            drawCircle(Palette.track, (size.width - width) / 2, style = Stroke(width))
            drawArc(
                Palette.accent,
                startAngle = -90f,
                sweepAngle = 180f,
                useCenter = false,
                topLeft = Offset(width / 2, width / 2),
                size = Size(size.width - width, size.height - width),
                style = Stroke(width, cap = StrokeCap.Round),
            )
        }
        HabitDayState.OPEN -> {
            val dash = (2 * Math.PI * outlineRadius / (2 * DASHES)).toFloat()
            val dashed = PathEffect.dashPathEffect(floatArrayOf(dash, dash))
            drawCircle(Palette.outline, outlineRadius, style = Stroke(line, pathEffect = dashed))
        }
        HabitDayState.MISSED -> drawCircle(Palette.outline, outlineRadius, style = Stroke(line))
        HabitDayState.SKIPPED -> {
            drawCircle(Palette.track)
            // From edge to edge of the disc, at 45 degrees.
            val inset = size.width * (1 - Math.sqrt(0.5).toFloat()) / 2
            drawLine(
                Palette.outline,
                Offset(inset, size.height - inset),
                Offset(size.width - inset, inset),
                line,
                StrokeCap.Round,
            )
        }
        HabitDayState.NOT_DUE,
        HabitDayState.FREE -> drawCircle(Palette.track)
        HabitDayState.HAPPENED ->
            drawRoundRect(Palette.muted, cornerRadius = CornerRadius(size.width * MARK_CORNER))
        HabitDayState.FUTURE,
        HabitDayState.NOT_COUNTED -> Unit
    }
}
