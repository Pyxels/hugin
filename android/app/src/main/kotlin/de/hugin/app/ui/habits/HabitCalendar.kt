package de.hugin.app.ui.habits

import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.letter
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HabitDayState
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.temporal.ChronoUnit
import kotlinx.coroutines.launch

/** The pages count months from here, so a new month moves none of them. */
private val FirstMonth = YearMonth.of(2001, 1)

/** The most a month can touch, so that every page is as high. */
private const val WEEKS = 6

private const val DASHES = 10

private fun monthPage(day: LocalDate) =
    ChronoUnit.MONTHS.between(FirstMonth, YearMonth.from(day)).toInt()

/** The months of a habit up to the one of [today], opened at the one of [selected]. */
@Composable
fun HabitCalendar(
    core: Core,
    id: String,
    selected: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
) {
    val last = monthPage(today)
    val pager = rememberPagerState(monthPage(selected).coerceAtMost(last)) { last + 1 }
    val scope = rememberCoroutineScope()
    fun turn(pages: Int) {
        scope.launch { pager.animateScrollToPage(pager.currentPage + pages) }
    }
    Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                FirstMonth.plusMonths(pager.currentPage.toLong()).long(),
                Modifier.weight(1f),
                style = MaterialTheme.typography.titleMedium,
            )
            RoundButton(
                R.drawable.ic_chevron_left,
                stringResource(R.string.month_previous),
                { turn(-1) },
                color = Palette.track,
            )
            RoundButton(
                R.drawable.ic_chevron_right,
                stringResource(R.string.month_next),
                { turn(1) },
                color = Palette.track,
                enabled = pager.currentPage < last,
            )
        }
        Row(Modifier.clearAndSetSemantics {}) {
            DayOfWeek.entries.forEach {
                Text(
                    it.letter(),
                    Modifier.weight(1f),
                    color = Palette.muted,
                    textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
        HorizontalPager(pager, key = { it }) { page ->
            Month(core, id, FirstMonth.plusMonths(page.toLong()), selected, today, onPick)
        }
        Legend()
    }
}

@Composable
private fun Month(
    core: Core,
    id: String,
    month: YearMonth,
    selected: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
) {
    val first = month.atDay(1)
    val days = core.query(id, first, today) { it.habitMonth(id, first, today) }?.value
    val monday = first.with(DayOfWeek.MONDAY)
    Column(Modifier.selectableGroup()) {
        for (week in 0 until WEEKS) {
            Row(Modifier.fillMaxWidth().height(Space.touchTarget)) {
                for (n in 0..6) {
                    val day = monday.plusDays(week * 7L + n)
                    if (YearMonth.from(day) == month) {
                        val state = days?.getOrNull(day.dayOfMonth - 1)?.state
                        Day(
                            day,
                            // Until it is read it looks like a day to come.
                            state ?: HabitDayState.FUTURE,
                            isSelected = day == selected,
                            isToday = day == today,
                            onPick = { onPick(day) },
                        )
                    } else {
                        Spacer(Modifier.weight(1f))
                    }
                }
            }
        }
    }
}

@Composable
private fun RowScope.Day(
    day: LocalDate,
    state: HabitDayState,
    isSelected: Boolean,
    isToday: Boolean,
    onPick: () -> Unit,
) {
    val name = stringResource(state.label)
    val description = stringResource(R.string.habit_day, day.long(), name)
    val shape = MaterialTheme.shapes.small
    Box(
        Modifier.weight(1f)
            .height(Space.touchTarget)
            .clip(shape)
            .then(
                if (isSelected) Modifier.border(ChartMark.line, Palette.text, shape) else Modifier
            )
            .selectable(
                isSelected,
                enabled = state != HabitDayState.FUTURE,
                role = Role.Tab,
                onClick = onPick,
            )
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(ChartMark.ring)) { mark(state) }
        Text(
            day.dayOfMonth.toString(),
            Modifier.clearAndSetSemantics {},
            color =
                when (state) {
                    HabitDayState.DONE -> Palette.onAccent
                    HabitDayState.FUTURE -> Palette.muted
                    else -> Palette.text
                },
            fontWeight = if (isToday) FontWeight.ExtraBold else null,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}

@Composable
private fun Legend() {
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        (HabitDayState.entries - HabitDayState.FUTURE).forEach { state ->
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Canvas(Modifier.size(IconSize.small)) { mark(state) }
                Text(
                    stringResource(state.label),
                    color = Palette.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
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
        }

/** Tells the states apart by shape: disc, half ring, ring, dashed ring, crossed disc, pale disc. */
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
        HabitDayState.NOT_DUE -> drawCircle(Palette.track)
        HabitDayState.FUTURE -> Unit
    }
}
