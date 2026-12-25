package de.hugin.app.ui.checkins

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.CalendarDay
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LegendItem
import de.hugin.app.ui.components.MonthCalendar
import de.hugin.app.ui.settings.GroupScreen
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.CheckInMonthDay
import de.hugin.bridge.MoodSpan
import java.time.LocalDate
import java.time.YearMonth

/** A month with a face for how each day was, which opens the day, and the mood over time. */
@Composable
fun CheckInsScreen(
    core: Core,
    today: LocalDate,
    onBack: () -> Unit,
    onOpen: (LocalDate) -> Unit,
) {
    var month by rememberSaveable { mutableStateOf(YearMonth.from(today)) }
    var span by rememberSaveable { mutableStateOf(MoodSpan.FOUR_WEEKS) }
    val monthDays = core.checkInDays(month, today)
    val mood = core.query(span, today) { it.mood(span, today) }?.value
    val comparisons = core.query(today) { it.moodComparisons(today) }?.value
    GroupScreen(
        stringResource(R.string.check_in_past),
        onBack,
        isLoaded = monthDays != null && mood != null && comparisons != null,
        about = stringResource(R.string.check_in_past_open),
    ) {
        HuginCard {
            MonthCalendar(
                today,
                today,
                onOpen,
                legend = { Legend(monthDays.orEmpty()) },
                markBelow = IconSize.large + ChartMark.line * 2,
                onTurned = { month = it },
            ) { shown ->
                val days = core.checkInDays(shown, today)
                List(shown.lengthOfMonth()) { days?.getOrNull(it).day() }
            }
        }
        mood?.let { MoodCard(it, span, today, onPick = { picked -> span = picked }, onOpen) }
        comparisons?.let { MoodComparisonsCard(it) }
    }
}

/** Null until it is read. */
@Composable
private fun Core.checkInDays(month: YearMonth, today: LocalDate): List<CheckInMonthDay>? {
    val first = month.atDay(1)
    return query(first, today) { it.checkInMonth(first, today) }?.value
}

/** Until it is read it looks like a day to come. */
@Composable
private fun CheckInMonthDay?.day(): CalendarDay {
    val rating = this?.rating?.toInt()
    val isFuture = this?.isFuture != false
    val hasCheckIn = this?.hasCheckIn == true
    return CalendarDay(
        stringResource(
            when {
                rating != null -> RatingWords[rating - 1]
                hasCheckIn -> R.string.check_in_only_morning
                isFuture -> R.string.habit_state_future
                else -> R.string.check_in_none
            }
        ),
        color = if (isFuture) Palette.muted else Palette.text,
        isEnabled = !isFuture,
    ) {
        // Clear of the frame of the chosen day.
        inset(horizontal = 0f, vertical = ChartMark.line.toPx()) {
            if (rating != null) ratingFace(rating) else if (hasCheckIn) ring()
        }
    }
}

/** Only what the month has. */
@Composable
private fun Legend(days: List<CheckInMonthDay>) {
    val ratings = days.mapNotNull { it.rating?.toInt() }.toSet()
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        RatingWords.forEachIndexed { index, word ->
            if (index + 1 in ratings)
                LegendItem(stringResource(word)) { RatingFace(index + 1, IconSize.large) }
        }
        if (days.any { it.hasCheckIn && it.rating == null })
            LegendItem(stringResource(R.string.check_in_only_morning)) {
                Canvas(Modifier.size(IconSize.large)) { ring() }
            }
    }
}

private fun DrawScope.ring() {
    val line = ChartMark.line.toPx()
    drawCircle(Palette.outline, (size.minDimension - line) / 2, style = Stroke(line))
}
