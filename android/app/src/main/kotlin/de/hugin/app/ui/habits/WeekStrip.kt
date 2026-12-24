package de.hugin.app.ui.habits

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.movingShare
import de.hugin.app.ui.letter
import de.hugin.app.ui.long
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HabitWeekDay
import java.time.LocalDate
import java.time.YearMonth
import java.time.temporal.ChronoUnit

/** A Monday. The pages of the strip count weeks from here, so a new week moves none of them. */
private val FirstWeek = LocalDate.of(2001, 1, 1)

fun weekPage(day: LocalDate): Int = ChronoUnit.WEEKS.between(FirstWeek, day).toInt()

/** The weeks up to the one of [today], each day with the share of its habits that are done. */
@Composable
fun WeekStrip(
    core: Core,
    pager: PagerState,
    selected: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
) {
    HuginCard(contentPadding = PaddingValues(vertical = Space.gap)) {
        HorizontalPager(pager, key = { it }) { page ->
            val monday = FirstWeek.plusWeeks(page.toLong())
            val week = core.query(monday, today) { it.habitsWeek(monday, today) }?.value
            Column(
                Modifier.padding(horizontal = Space.gap),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(Space.tight),
            ) {
                Label(monthsFrom(monday))
                Row(Modifier.fillMaxWidth().selectableGroup()) {
                    for (n in 0..6) {
                        val day = monday.plusDays(n.toLong())
                        WeekDay(day, week?.get(n), day == selected, onPick = { onPick(day) })
                    }
                }
            }
        }
    }
}

/** December 2026, Nov to Dec 2026 or Dec 2026 to Jan 2027 */
@Composable
private fun monthsFrom(monday: LocalDate): String {
    val first = YearMonth.from(monday)
    val last = YearMonth.from(monday.plusDays(6))
    if (first == last) return first.long()
    val from = if (first.year == last.year) first.month.short() else first.short()
    return stringResource(R.string.habits_week_months, from, last.short())
}

/** [progress] is null until it is read. */
@Composable
private fun RowScope.WeekDay(
    day: LocalDate,
    progress: HabitWeekDay?,
    isSelected: Boolean,
    onPick: () -> Unit,
) {
    val color = if (isSelected) Palette.text else Palette.muted
    val weight = if (isSelected) FontWeight.ExtraBold else null
    val description =
        stringResource(
            R.string.habits_done_on,
            day.long(),
            progress?.done?.toInt() ?: 0,
            progress?.total?.toInt() ?: 0,
        )
    Column(
        Modifier.weight(1f)
            .clip(MaterialTheme.shapes.small)
            .selectable(isSelected, role = Role.Tab, onClick = onPick)
            .semantics { contentDescription = description }
            .padding(vertical = Space.tight),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        Text(
            day.dayOfWeek.letter(),
            Modifier.clearAndSetSemantics {},
            color = color,
            fontWeight = weight,
            style = MaterialTheme.typography.bodyMedium,
        )
        Box(Modifier.size(ChartMark.ring), contentAlignment = Alignment.Center) {
            // What is read first is just there.
            key(progress == null) { Ring(progress?.share ?: 0.0) }
            Text(
                day.dayOfMonth.toString(),
                Modifier.clearAndSetSemantics {},
                color = if (progress?.isFuture == false) Palette.text else color,
                fontWeight = weight,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}

@Composable
private fun Ring(share: Double) {
    val shown = movingShare(share)
    Canvas(Modifier.size(ChartMark.ring)) {
        val line = ChartMark.ringLine.toPx()
        val stroke = Stroke(line, cap = StrokeCap.Round)
        drawCircle(Palette.track, (size.width - line) / 2, style = stroke)
        if (shown.value > 0) {
            drawArc(
                Palette.accent,
                startAngle = -90f,
                sweepAngle = 360f * shown.value,
                useCenter = false,
                topLeft = Offset(line / 2, line / 2),
                size = Size(size.width - line, size.height - line),
                style = stroke,
            )
        }
    }
}
