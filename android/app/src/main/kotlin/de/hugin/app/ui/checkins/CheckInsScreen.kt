package de.hugin.app.ui.checkins

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.CalendarDay
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LegendItem
import de.hugin.app.ui.components.MonthCalendar
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.long
import de.hugin.app.ui.settings.GroupScreen
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.CheckIn
import de.hugin.bridge.CheckInMonthDay
import de.hugin.bridge.CheckInPart
import de.hugin.bridge.CheckInStep
import de.hugin.bridge.MorningSignal
import java.time.LocalDate
import java.time.YearMonth
import kotlinx.coroutines.launch

/**
 * A month with a face for how each day was, both check-ins of the chosen day, and the mood over
 * time.
 */
@Composable
fun CheckInsScreen(
    core: Core,
    today: LocalDate,
    onBack: () -> Unit,
    onOpen: (CheckInOnDay) -> Unit,
) {
    var selected by rememberSaveable { mutableStateOf(today) }
    var month by rememberSaveable { mutableStateOf(YearMonth.from(selected)) }
    var deleting by rememberSaveable { mutableStateOf<CheckInPart?>(null) }
    // Another one makes the calendar anew, at the month of the day.
    var openings by rememberSaveable { mutableIntStateOf(0) }
    val scroll = rememberScrollState()
    val scope = rememberCoroutineScope()
    val day = core.query(selected) { it.checkInDay(selected) }?.value
    GroupScreen(stringResource(R.string.check_in_past), onBack, isLoaded = day != null, scroll) {
        HuginCard {
            key(openings) {
                MonthCalendar(
                    selected,
                    today,
                    { selected = it },
                    legend = { Legend(core.checkInDays(month, today).orEmpty()) },
                    markBelow = IconSize.large + ChartMark.line * 2,
                    onTurned = { month = it },
                ) { shown ->
                    val days = core.checkInDays(shown, today)
                    List(shown.lengthOfMonth()) { days?.getOrNull(it).day() }
                }
            }
        }
        if (day == null) return@GroupScreen
        Text(
            selected.long(),
            Modifier.padding(horizontal = Space.tight).semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        CheckInPart.entries.forEach { part ->
            val isMorning = part == CheckInPart.MORNING
            PartCard(
                part,
                if (isMorning) day.morning else day.evening,
                day.signal.takeIf { isMorning },
                onOpen = { onOpen(CheckInOnDay(selected, part, CheckInStep.RATING)) },
                onDelete = { deleting = part },
            )
        }
        MoodCard(core, today) {
            selected = it
            month = YearMonth.from(it)
            openings += 1
            scope.launch { scroll.animateScrollTo(0, Motion.change()) }
        }
        MoodComparisonsCard(core, today)
    }
    deleting?.let { part ->
        DeleteDialog(
            stringResource(
                when (part) {
                    CheckInPart.MORNING -> R.string.check_in_delete_morning
                    CheckInPart.EVENING -> R.string.check_in_delete_evening
                },
                selected.withWeekday(),
            ),
            onDelete = { core.send { it.deleteCheckIn(selected, part) } },
            onClose = { deleting = null },
        )
    }
}

/** Null until it is read. */
@Composable
private fun Core.checkInDays(month: YearMonth, today: LocalDate): List<CheckInMonthDay>? {
    val first = month.atDay(1)
    return query(first, today) { it.checkInMonth(first, today) }?.value
}

@Composable
private fun PartCard(
    part: CheckInPart,
    checkIn: CheckIn?,
    signal: MorningSignal?,
    onOpen: () -> Unit,
    onDelete: () -> Unit,
) {
    HuginCard {
        CardLabel(part.icon, stringResource(part.title))
        if (checkIn == null) {
            NoneText(stringResource(R.string.check_in_none))
        } else {
            Answers(checkIn)
            signal?.let { SignalView(it) }
        }
        Row(
            Modifier.padding(top = Space.tight),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            if (checkIn != null) DeleteButton(onClick = onDelete)
            OutlinedButton(onOpen, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                Text(
                    stringResource(
                        if (checkIn == null) R.string.check_in_add else R.string.check_in_change
                    )
                )
            }
        }
    }
}

@Composable
private fun Answers(checkIn: CheckIn) {
    checkIn.rating?.toInt()?.let { rating ->
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RatingFace(rating, IconSize.mark)
            Text(
                stringResource(RatingWords[rating - 1]),
                style = MaterialTheme.typography.titleLarge,
            )
        }
    }
    checkIn.pain?.let { pain ->
        val text = stringResource(pain.label)
        val place = checkIn.place
        Text(
            if (place == null) text else stringResource(R.string.pain_at, text, place),
            style = MaterialTheme.typography.bodyLarge,
        )
    }
    if (checkIn.tags.isNotEmpty()) {
        Text(checkIn.tags.joinToString(), style = MaterialTheme.typography.bodyLarge)
    }
    checkIn.note?.let { Text(it, style = MaterialTheme.typography.titleSmall) }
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
