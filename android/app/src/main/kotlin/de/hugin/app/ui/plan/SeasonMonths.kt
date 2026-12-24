package de.hugin.app.ui.plan

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.MONTH_WEEKS
import de.hugin.app.ui.components.Months
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.bridge.PlanColumn
import de.hugin.bridge.PlanMonthDay
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.YearMonth

/** The plan by month, and below it the day that is chosen in it. */
@Composable
fun SeasonMonths(
    core: Core,
    chosen: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
    actions: TrainingActions,
) {
    val training = core.query(chosen, today) { it.planTraining(chosen, LocalDateTime.now()) }?.value
    Column(
        Modifier.fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        HuginCard(contentPadding = PaddingValues(Space.gap)) {
            Months(chosen, today, LastDay) { month ->
                val days = core.query(month, today) { it.planMonth(month.atDay(1), today) }?.value
                Month(month, days, chosen, today, onPick)
            }
        }
        if (training != null) DayCard(training, easier = null, today, actions)
        LineButton(
            stringResource(R.string.plan_show_week),
            { actions.onShowDay(chosen) },
            Modifier.fillMaxWidth(),
        )
    }
}

/** Every page is as high, also while its [days] are read. */
@Composable
private fun Month(
    month: YearMonth,
    days: List<PlanMonthDay>?,
    chosen: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
) {
    val monday = month.atDay(1).with(DayOfWeek.MONDAY)
    Column(Modifier.selectableGroup()) {
        for (week in 0 until MONTH_WEEKS) {
            val first = monday.plusWeeks(week.toLong())
            val inWeek =
                List(7) { n ->
                    val day = first.plusDays(n.toLong())
                    days?.getOrNull(day.dayOfMonth - 1)?.takeIf { YearMonth.from(day) == month }
                }
            // A week of only other days keeps its height, unseen.
            val isInMonth = first <= month.atEndOfMonth() && first.plusDays(6) >= month.atDay(1)
            Box(Modifier.height(IntrinsicSize.Min).alpha(if (isInMonth) 1f else 0f)) {
                TimeOffBands(inWeek)
                Row(Modifier.fillMaxWidth()) {
                    inWeek.forEachIndexed { n, content ->
                        val day = first.plusDays(n.toLong())
                        MonthDay(
                            day,
                            content?.column,
                            isInMonth = YearMonth.from(day) == month,
                            isChosen = day == chosen,
                            isToday = day == today,
                            onPick,
                        )
                    }
                }
            }
        }
    }
}

/** A ground with the name under each row of days off. */
@Composable
private fun TimeOffBands(week: List<PlanMonthDay?>) {
    val names = week.map { it?.column?.timeOff }
    var start = 0
    while (start < names.size) {
        val name = names[start]
        var end = start + 1
        while (end < names.size && names[end] == name) end++
        if (name != null) Band(start, end, name)
        start = end
    }
}

@Composable
private fun Band(start: Int, end: Int, name: String) {
    Row(Modifier.fillMaxSize().padding(vertical = ChartMark.line).clearAndSetSemantics {}) {
        if (start > 0) Spacer(Modifier.weight(start.toFloat()))
        Box(
            Modifier.weight((end - start).toFloat()).fillMaxHeight().timeOffGround(),
            contentAlignment = Alignment.BottomCenter,
        ) {
            Text(
                name,
                Modifier.padding(horizontal = Space.tight, vertical = Space.tight),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (end < 7) Spacer(Modifier.weight((7 - end).toFloat()))
    }
}

@Composable
private fun RowScope.MonthDay(
    day: LocalDate,
    column: PlanColumn?,
    isInMonth: Boolean,
    isChosen: Boolean,
    isToday: Boolean,
    onPick: (LocalDate) -> Unit,
) {
    val isRace = column?.race != null
    val shape = MaterialTheme.shapes.small
    val description =
        if (column == null) day.long()
        else stringResource(R.string.calendar_day, day.long(), column.about())
    val button =
        if (!isInMonth) Modifier.clearAndSetSemantics {}
        else
            Modifier.selectable(isChosen, role = Role.Tab) { onPick(day) }
                .semantics { contentDescription = description }
    Column(
        Modifier.weight(1f)
            .clip(shape)
            .background(if (isRace) Palette.text else Color.Transparent)
            .border(
                ChartMark.line,
                if (isChosen && isInMonth) Palette.accent else Color.Transparent,
                shape,
            )
            .then(button)
            .padding(vertical = Space.tight),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            day.dayOfMonth.toString(),
            Modifier.clearAndSetSemantics {},
            color =
                when {
                    isRace -> Palette.surface
                    isInMonth -> Palette.text
                    else -> Palette.muted
                },
            fontWeight = if (isToday) FontWeight.ExtraBold else null,
            softWrap = false,
            style = MaterialTheme.typography.bodyMedium,
        )
        Box(
            Modifier.height(WeekMark.monthHeight + ChartMark.dotGap),
            contentAlignment = if (isRace) Alignment.Center else Alignment.BottomCenter,
        ) {
            if (isRace) {
                Icon(
                    painterResource(R.drawable.ic_flag),
                    contentDescription = null,
                    Modifier.size(IconSize.large),
                    tint = Palette.surface,
                )
            } else if (column != null && column.parts.any { it.minutes > 0u }) {
                DayBar(column, ColumnLook.Month)
            }
        }
    }
}
