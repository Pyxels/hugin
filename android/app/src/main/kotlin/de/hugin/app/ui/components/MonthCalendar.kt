package de.hugin.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.letter
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.temporal.ChronoUnit
import kotlinx.coroutines.launch

/** The pages count months from here, so a new month moves none of them. */
private val FirstMonth = YearMonth.of(2001, 1)

/** The most a month can touch, so that every page is as high. */
private const val WEEKS = 6

private fun monthPage(day: LocalDate) =
    ChronoUnit.MONTHS.between(FirstMonth, YearMonth.from(day)).toInt()

/**
 * How a day looks: [mark] is drawn under its number, which has the [color], and [label] says it.
 */
class CalendarDay(
    val label: String,
    val color: Color,
    val isEnabled: Boolean,
    val mark: DrawScope.() -> Unit,
)

/**
 * Months to turn, up to the one of [today], opened at the one of [selected]. [days] gives every day
 * of a month.
 */
@Composable
fun MonthCalendar(
    selected: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
    legend: @Composable () -> Unit,
    days: @Composable (YearMonth) -> List<CalendarDay>,
) {
    val last = monthPage(today)
    val pager = rememberPagerState(monthPage(selected).coerceAtMost(last)) { last + 1 }
    val scope = rememberCoroutineScope()
    fun turn(pages: Int) {
        scope.launch {
            pager.animateScrollToPage(pager.currentPage + pages, animationSpec = Motion.change())
        }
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
            val month = FirstMonth.plusMonths(page.toLong())
            Month(month, days(month), selected, today, onPick)
        }
        legend()
    }
}

@Composable
private fun Month(
    month: YearMonth,
    days: List<CalendarDay>,
    selected: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
) {
    val monday = month.atDay(1).with(DayOfWeek.MONDAY)
    Column(Modifier.selectableGroup()) {
        for (week in 0 until WEEKS) {
            Row(Modifier.fillMaxWidth().height(Space.touchTarget)) {
                for (n in 0..6) {
                    val day = monday.plusDays(week * 7L + n)
                    if (YearMonth.from(day) == month) {
                        Day(
                            day,
                            days[day.dayOfMonth - 1],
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
    look: CalendarDay,
    isSelected: Boolean,
    isToday: Boolean,
    onPick: () -> Unit,
) {
    val description = stringResource(R.string.calendar_day, day.long(), look.label)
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
                enabled = look.isEnabled,
                role = Role.Tab,
                onClick = onPick,
            )
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(ChartMark.ring)) { look.mark(this) }
        Text(
            day.dayOfMonth.toString(),
            Modifier.clearAndSetSemantics {},
            color = look.color,
            fontWeight = if (isToday) FontWeight.ExtraBold else null,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}
