package de.hugin.app.ui.plan

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.CalendarDay
import de.hugin.app.ui.components.MonthCalendar
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.PlanPickedDays
import java.time.LocalDate

/** The first and the last day are filled, with a band between them. */
@Composable
fun DaysCalendar(days: PlanPickedDays, today: LocalDate, onTap: (LocalDate) -> Unit) {
    Text(
        // It names the day for every tap to be read out, also one that starts anew.
        if (days.awaitsLast) stringResource(R.string.plan_pick_last, days.first.withWeekday())
        else stringResource(R.string.plan_pick_first),
        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        color = Palette.muted,
        style = MaterialTheme.typography.bodySmall,
    )
    MonthCalendar(days.first, today, onTap, legend = {}, last = LastDay, hasFrame = false) { month
        ->
        List(month.lengthOfMonth()) {
            val day = month.atDay(it + 1)
            val isEnd = day == days.first || day == days.last
            val label =
                when {
                    day !in days.first..days.last -> null
                    days.first == days.last -> R.string.plan_only_day
                    day == days.first -> R.string.plan_first_day
                    day == days.last -> R.string.plan_last_day
                    else -> R.string.plan_day_between
                }
            CalendarDay(
                label?.let { stringResource(it) }.orEmpty(),
                if (isEnd) Palette.onAccent else Palette.text,
                isEnabled = true,
            ) {
                if (label == null) return@CalendarDay
                val left = if (day == days.first) size.width / 2 else -size.width
                val right = if (day == days.last) size.width / 2 else size.width * 2
                drawRect(Palette.track, Offset(left, 0f), Size(right - left, size.height))
                if (isEnd) drawCircle(Palette.accent)
            }
        }
    }
}
