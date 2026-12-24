package de.hugin.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import de.hugin.app.R
import de.hugin.app.ui.letter
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.temporal.ChronoUnit
import kotlinx.coroutines.launch

/** The pages count months from here, so a new month moves none of them. */
private val FirstMonth = YearMonth.of(2001, 1)

/** The most a month can touch, so that every page is as high. */
const val MONTH_WEEKS = 6

private fun monthPage(day: LocalDate) =
    ChronoUnit.MONTHS.between(FirstMonth, YearMonth.from(day)).toInt()

/**
 * How a day looks: [mark] is drawn behind or below its number, which has the [color], and [label]
 * says it.
 */
class CalendarDay(
    val label: String,
    val color: Color,
    val isEnabled: Boolean,
    val mark: DrawScope.() -> Unit,
)

/**
 * Months to turn, up to the one of [last], opened at the one of [selected]. When they go on after
 * the one of [today], a button leads back to it, and [onTurned] gets the one that was turned to.
 * The marks are drawn behind the numbers, or with this height [markBelow] them, and [hasFrame] puts
 * one around the selected day.
 */
@Composable
fun MonthCalendar(
    selected: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
    legend: @Composable () -> Unit,
    last: LocalDate = today,
    markBelow: Dp? = null,
    hasFrame: Boolean = true,
    onTurned: (YearMonth) -> Unit = {},
    days: @Composable (YearMonth) -> List<CalendarDay>,
) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
        Months(selected, today, last, onTurned) { month ->
            Month(month, days(month), selected, today, markBelow, hasFrame, onPick)
        }
        legend()
    }
}

/** The same with each [month] as it likes, below the letters of the weekdays. */
@Composable
fun Months(
    selected: LocalDate,
    today: LocalDate,
    last: LocalDate,
    onTurned: (YearMonth) -> Unit = {},
    month: @Composable (YearMonth) -> Unit,
) {
    val lastPage = monthPage(last)
    val thisMonth = monthPage(today)
    val pager = rememberPagerState(monthPage(selected).coerceAtMost(lastPage)) { lastPage + 1 }
    val scope = rememberCoroutineScope()
    fun turnTo(page: Int) {
        scope.launch { pager.animateScrollToPage(page, animationSpec = Motion.change()) }
    }
    val turned by rememberUpdatedState(onTurned)
    val settled = pager.settledPage
    // Not for the month it opened at.
    var lastSettled by rememberSaveable { mutableIntStateOf(settled) }
    LaunchedEffect(settled) {
        if (settled != lastSettled) turned(FirstMonth.plusMonths(settled.toLong()))
        lastSettled = settled
    }
    Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val title = FirstMonth.plusMonths(pager.currentPage.toLong()).long()
            if (lastPage > thisMonth) {
                TitleBack(
                    title,
                    isThisMonth = pager.currentPage == thisMonth,
                    onBack = { turnTo(thisMonth) },
                )
            } else {
                Text(title, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            }
            RoundButton(
                R.drawable.ic_chevron_left,
                stringResource(R.string.month_previous),
                { turnTo(pager.currentPage - 1) },
                color = Palette.track,
            )
            RoundButton(
                R.drawable.ic_chevron_right,
                stringResource(R.string.month_next),
                { turnTo(pager.currentPage + 1) },
                color = Palette.track,
                enabled = pager.currentPage < lastPage,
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
        // One is read before it is swiped in.
        HorizontalPager(pager, key = { it }, beyondViewportPageCount = 1) { page ->
            month(FirstMonth.plusMonths(page.toLong()))
        }
    }
}

/** The month, and under it the way back to this one. */
@Composable
private fun RowScope.TitleBack(title: String, isThisMonth: Boolean, onBack: () -> Unit) {
    Column(
        Modifier.weight(1f)
            // A rounder one would cut the first letter.
            .clip(RoundedCornerShape(Radius.barEnd))
            .clickable(enabled = !isThisMonth, role = Role.Button, onClick = onBack)
            .heightIn(min = Space.touchTarget),
        verticalArrangement = Arrangement.Center,
    ) {
        Text(title, style = MaterialTheme.typography.titleMedium)
        Text(
            stringResource(if (isThisMonth) R.string.month_this else R.string.month_back),
            color = if (isThisMonth) Palette.muted else Palette.accent,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

/** Of a day with its mark below, with the space above it. */
@Composable
private fun numberHeight(): Dp {
    val number = rememberTextMeasurer().measure("0", MaterialTheme.typography.bodyMedium)
    return with(LocalDensity.current) { number.size.height.toDp() } + ChartMark.line
}

/** What a mark stands for. */
@Composable
fun LegendItem(text: String, mark: @Composable () -> Unit) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        mark()
        Text(text, color = Palette.muted, style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun Month(
    month: YearMonth,
    days: List<CalendarDay>,
    selected: LocalDate,
    today: LocalDate,
    markBelow: Dp?,
    hasFrame: Boolean,
    onPick: (LocalDate) -> Unit,
) {
    val height = markBelow?.let { numberHeight() + it } ?: Space.touchTarget
    val monday = month.atDay(1).with(DayOfWeek.MONDAY)
    Column(Modifier.selectableGroup()) {
        for (week in 0 until MONTH_WEEKS) {
            Row(Modifier.fillMaxWidth().height(height)) {
                for (n in 0..6) {
                    val day = monday.plusDays(week * 7L + n)
                    if (YearMonth.from(day) == month) {
                        Day(
                            day,
                            days[day.dayOfMonth - 1],
                            isSelected = day == selected,
                            isToday = day == today,
                            markBelow,
                            hasFrame,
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
    markBelow: Dp?,
    hasFrame: Boolean,
    onPick: () -> Unit,
) {
    val description =
        if (look.label.isEmpty()) day.long()
        else stringResource(R.string.calendar_day, day.long(), look.label)
    // A rounder one would cut the marks at its corners, or a band over several days.
    val shape =
        if (markBelow == null && hasFrame) MaterialTheme.shapes.small
        else RoundedCornerShape(Radius.barEnd)
    Box(
        Modifier.weight(1f)
            .fillMaxHeight()
            .clip(shape)
            .then(
                if (isSelected && hasFrame) Modifier.border(ChartMark.line, Palette.text, shape)
                else Modifier
            )
            .selectable(
                isSelected,
                enabled = look.isEnabled,
                role = Role.Tab,
                onClick = onPick,
            )
            .semantics { contentDescription = description },
        contentAlignment = if (markBelow == null) Alignment.Center else Alignment.TopCenter,
    ) {
        Canvas(
            if (markBelow == null) Modifier.size(ChartMark.ring)
            else Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(markBelow)
        ) {
            look.mark(this)
        }
        Text(
            day.dayOfMonth.toString(),
            Modifier.padding(top = if (markBelow == null) 0.dp else ChartMark.line)
                .clearAndSetSemantics {},
            color = look.color,
            fontWeight = if (isToday) FontWeight.ExtraBold else null,
            overflow = TextOverflow.Visible,
            softWrap = false,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}
