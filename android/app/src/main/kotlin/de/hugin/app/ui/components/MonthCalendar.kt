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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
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
private const val WEEKS = 6

private fun monthPage(day: LocalDate) =
    ChronoUnit.MONTHS.between(FirstMonth, YearMonth.from(day)).toInt()

/**
 * How a day looks: [mark] is drawn under its number, which has the [color], and [label] says it.
 * With a [CalendarRoom] the mark fills that instead, as wide as the day.
 */
class CalendarDay(
    val label: String,
    val color: Color,
    val isEnabled: Boolean,
    val mark: DrawScope.() -> Unit,
)

/**
 * Every day of a month, and what stands beside each week that has one of them, given the
 * [CalendarRoom] for it.
 */
class CalendarMonth(
    val days: List<CalendarDay>,
    val weeks: List<@Composable () -> Unit> = listOf(),
)

/**
 * For marks that do not fit around a number: [under] it, [below] the frame of a selected day, and
 * [beside] each week.
 */
class CalendarRoom(val under: Dp, val below: Dp, val beside: Dp)

/**
 * Months to turn, up to the one of [last], opened at the one of [selected]. When they go on after
 * the one of [today], a button leads back to it. [onTurned] gets the month that was turned to.
 */
@Composable
fun MonthCalendar(
    selected: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
    legend: @Composable () -> Unit,
    last: LocalDate = today,
    room: CalendarRoom? = null,
    onTurned: (YearMonth) -> Unit = {},
    content: @Composable (YearMonth) -> CalendarMonth,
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
    val height = room?.let { numberHeight() + it.under + it.below } ?: Space.touchTarget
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
        Row(Modifier.padding(start = room?.beside ?: 0.dp).clearAndSetSemantics {}) {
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
        HorizontalPager(
            pager,
            key = { it },
            // For what fills the room to be there when a month is swiped in.
            beyondViewportPageCount = if (room == null) 0 else 1,
        ) { page ->
            val month = FirstMonth.plusMonths(page.toLong())
            Month(month, content(month), selected, today, height, room, onPick)
        }
        legend()
    }
}

/** Of a day in a [CalendarRoom], with the space above it. */
@Composable
private fun numberHeight(): Dp {
    val number = rememberTextMeasurer().measure("0", MaterialTheme.typography.bodyMedium)
    return with(LocalDensity.current) { number.size.height.toDp() } + ChartMark.line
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
    content: CalendarMonth,
    selected: LocalDate,
    today: LocalDate,
    height: Dp,
    room: CalendarRoom?,
    onPick: (LocalDate) -> Unit,
) {
    val monday = month.atDay(1).with(DayOfWeek.MONDAY)
    Column(Modifier.selectableGroup()) {
        for (week in 0 until WEEKS) {
            Row(Modifier.fillMaxWidth().height(height)) {
                if (room != null) {
                    Box(
                        Modifier.width(room.beside).fillMaxHeight(),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        content.weeks.getOrNull(week)?.invoke()
                    }
                }
                for (n in 0..6) {
                    val day = monday.plusDays(week * 7L + n)
                    if (YearMonth.from(day) == month) {
                        Day(
                            day,
                            content.days[day.dayOfMonth - 1],
                            room,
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
    room: CalendarRoom?,
    isSelected: Boolean,
    isToday: Boolean,
    onPick: () -> Unit,
) {
    val description =
        if (look.label.isEmpty()) day.long()
        else stringResource(R.string.calendar_day, day.long(), look.label)
    // A rounder one would cut the marks at its corners.
    val shape = if (room == null) MaterialTheme.shapes.small else RoundedCornerShape(Radius.barEnd)
    Box(Modifier.weight(1f).fillMaxHeight()) {
        if (room != null) {
            Canvas(
                Modifier.align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .height(room.under + room.below)
            ) {
                look.mark(this)
            }
        }
        Box(
            Modifier.fillMaxSize()
                .padding(bottom = room?.below ?: 0.dp)
                .clip(shape)
                .then(
                    if (isSelected) Modifier.border(ChartMark.line, Palette.text, shape)
                    else Modifier
                )
                .selectable(
                    isSelected,
                    enabled = look.isEnabled,
                    role = Role.Tab,
                    onClick = onPick,
                )
                .semantics { contentDescription = description },
            contentAlignment = if (room == null) Alignment.Center else Alignment.TopCenter,
        ) {
            if (room == null) Canvas(Modifier.size(ChartMark.ring)) { look.mark(this) }
            Text(
                day.dayOfMonth.toString(),
                Modifier.padding(top = if (room == null) 0.dp else ChartMark.line)
                    .clearAndSetSemantics {},
                color = look.color,
                fontWeight = if (isToday) FontWeight.ExtraBold else null,
                overflow = TextOverflow.Visible,
                softWrap = false,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}
