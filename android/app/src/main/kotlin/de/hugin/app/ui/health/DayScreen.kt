package de.hugin.app.ui.health

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.layout
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.checkins.RatingFace
import de.hugin.app.ui.checkins.RatingWords
import de.hugin.app.ui.checkins.advice
import de.hugin.app.ui.checkins.color
import de.hugin.app.ui.checkins.label
import de.hugin.app.ui.checkins.title
import de.hugin.app.ui.coach.Part
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.dayOf
import de.hugin.app.ui.components.dayPage
import de.hugin.app.ui.dayAndLongMonth
import de.hugin.app.ui.duration
import de.hugin.app.ui.long
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.CircleIcon
import de.hugin.app.ui.plan.DOT
import de.hugin.app.ui.plan.EffortBar
import de.hugin.app.ui.plan.EffortIcon
import de.hugin.app.ui.plan.EffortKeys
import de.hugin.app.ui.plan.hasEffort
import de.hugin.app.ui.plan.icon
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.plan.sizes
import de.hugin.app.ui.plan.title
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.CheckIn
import de.hugin.bridge.CheckInPart
import de.hugin.bridge.HealthDay
import de.hugin.bridge.HealthDone
import de.hugin.bridge.HealthGap
import de.hugin.bridge.HealthJudged
import de.hugin.bridge.HealthMoment
import de.hugin.bridge.HealthMorningAfter
import de.hugin.bridge.HealthSide
import de.hugin.bridge.PlanWorkout
import de.hugin.bridge.SignalLevel
import java.time.LocalDate
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

/** One day from its night to its evening, and the morning after. */
@Composable
fun DayScreen(
    core: Core,
    day: LocalDate,
    moment: HealthMoment,
    onBack: () -> Unit,
    onOpenNight: (LocalDate) -> Unit,
    onOpenActivity: (Long) -> Unit,
    onOpenCheckIn: (LocalDate, CheckInPart) -> Unit,
) {
    val today = moment.today
    val last = dayPage(today)
    val pager = rememberPagerState(dayPage(day).coerceAtMost(last)) { last + 1 }
    val shown = dayOf(pager.currentPage)
    val first = core.query(shown, moment) { it.healthDay(shown, moment) }
    val scope = rememberCoroutineScope()
    val scroll = rememberScrollState()
    fun turnTo(target: LocalDate) {
        val page = dayPage(target).coerceIn(0, last)
        scope.launch { pager.animateScrollToPage(page, animationSpec = Motion.change()) }
    }
    Scaffold { padding ->
        if (first == null) return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(scroll)
                .padding(vertical = Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            val sides = Modifier.padding(horizontal = Space.screen)
            Box(sides) {
                SubHeader(
                    if (shown == today) stringResource(R.string.tab_today)
                    else shown.dayOfWeek.long(),
                    onBack,
                    if (shown == today) shown.long()
                    else if (shown.year == today.year) shown.dayAndLongMonth() else shown.short(),
                ) {
                    // The day it is on its way to, after several fast taps.
                    val target = dayOf(pager.targetPage)
                    Arrows(
                        R.string.day_before to target.minusDays(1),
                        R.string.day_after to target.plusDays(1).takeIf { it <= today },
                        ::turnTo,
                    )
                }
            }
            HorizontalPager(pager, key = { it }, verticalAlignment = Alignment.Top) { page ->
                val of = dayOf(page)
                val read = core.query(of, moment) { it.healthDay(of, moment) }?.value
                // There at once when coming back, or the screen would forget how far it was
                // scrolled.
                val story = read ?: first.value.takeIf { it.day == of }
                Column(sides, verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                    if (story == null) return@Column
                    Story(story, onOpenNight, onOpenActivity, onOpenCheckIn)
                    story.after?.let { after ->
                        val onTurn = {
                            turnTo(after.day)
                            scope.launch { scroll.animateScrollTo(0, Motion.change()) }
                            Unit
                        }
                        HuginCard(onClick = onTurn) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        stringResource(R.string.health_morning_after),
                                        style = MaterialTheme.typography.titleMedium,
                                    )
                                    Caption(after.text())
                                }
                                Chevron()
                            }
                        }
                    }
                }
            }
        }
    }
}

/** HRV 50 ms, low. Take it easy */
@Composable
private fun HealthMorningAfter.text(): String {
    if (gap != null) return stringResource(R.string.health_not_worn)
    val named =
        @Composable { judged: HealthJudged ->
            judged.value?.let {
                stringResource(
                    R.string.health_named_value,
                    stringResource(judged.measure.label),
                    judged.measure.text(it),
                )
            }
        }
    if (isCheckInOpen) return listOfNotNull(named(hrv), named(heartRate)).joinToString()
    val values =
        if (outside.isEmpty()) {
            listOfNotNull(named(hrv), stringResource(R.string.health_all_normal_inside))
        } else {
            outside.map {
                val judged = listOf(hrv, heartRate).find { row -> row.measure == it.measure }
                val value = judged?.let { row -> named(row) } ?: return@map it.text()
                val side =
                    if (it.side == HealthSide.LOW) R.string.health_low else R.string.health_high
                listOf(value, stringResource(side)).joinToString()
            }
        }
    val text = values.joinToString()
    return signal?.let {
        stringResource(R.string.health_and_signal, text, stringResource(it.advice))
    } ?: text
}

@Composable
private fun Story(
    day: HealthDay,
    onOpenNight: (LocalDate) -> Unit,
    onOpenActivity: (Long) -> Unit,
    onOpenCheckIn: (LocalDate, CheckInPart) -> Unit,
) {
    HuginCard {
        NightPart(day, onOpenNight)
        CheckInStory(
            CheckInPart.MORNING,
            day.morning,
            onOpenCheckIn = { onOpenCheckIn(day.day, it) },
        ) {
            day.signal?.let { SignalLine(it.level) }
            day.values.forEach { MeasureRow(it) }
        }
        day.done.forEach { done -> DonePart(done) { onOpenActivity(done.activity.id) } }
        day.marked.forEach { MarkedPart(it) }
        CheckInStory(
            CheckInPart.EVENING,
            day.evening,
            onOpenCheckIn = { onOpenCheckIn(day.day, it) },
            isLast = true,
        )
    }
}

/**
 * A part of the day, hanging on a line from its [icon] to the next one unless it [isLast]. In large
 * type the words need its room.
 */
@Composable
private fun Part(
    @DrawableRes icon: Int,
    isLast: Boolean = false,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val hasLine = !isLargeFont()
    val button =
        if (onClick == null) Modifier
        else
            Modifier.clip(MaterialTheme.shapes.small)
                .clickable(role = Role.Button, onClick = onClick)
    Row(
        button
            .fillMaxWidth()
            .drawBehind {
                if (!hasLine || isLast) return@drawBehind
                val x = IconSize.mark.toPx() / 2
                drawLine(
                    Palette.track,
                    Offset(x, IconSize.mark.toPx() + ChartMark.dot.toPx()),
                    Offset(x, size.height + Space.tight.toPx()),
                    ChartMark.line.toPx(),
                )
            }
            .padding(bottom = if (isLast) 0.dp else Space.gap),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        if (hasLine) CircleIcon(icon, IconSize.mark)
        Column(
            Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(Space.tight),
            content = content,
        )
    }
}

/**
 * What the part is, beside the middle of its icon. The touch target of a button at its [end]
 * reaches over the row.
 */
@Composable
private fun PartTitle(
    text: String,
    mark: @Composable () -> Unit = {},
    hasButton: Boolean = false,
    end: @Composable RowScope.() -> Unit,
) {
    val inRow =
        Modifier.fillMaxWidth().layout { measurable, constraints ->
            val row = measurable.measure(constraints)
            val mark = IconSize.mark.roundToPx()
            val isTarget = hasButton && row.height <= Space.touchTarget.roundToPx()
            val height = if (isTarget) mark else maxOf(row.height, mark)
            layout(row.width, height) { row.place(0, (height - row.height) / 2) }
        }
    StartAndEnd(inRow, end = end) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text,
                Modifier.weight(1f, fill = false).semantics { heading() },
                style = MaterialTheme.typography.titleMedium,
            )
            mark()
        }
    }
}

@Composable
private fun NightPart(day: HealthDay, onOpen: (LocalDate) -> Unit) {
    val night = day.night
    val from = night?.started?.short()
    val to = night?.ended?.short()
    Part(R.drawable.ic_moon, onClick = night?.let { { onOpen(it.day) } }) {
        PartTitle(
            stringResource(R.string.health_night),
            end = {
                if (from != null && to != null) {
                    Caption(
                        stringResource(R.string.signal_between, from, to),
                        Modifier.padding(end = Space.gap),
                    )
                }
                if (night != null) Chevron()
            },
        )
        if (night == null) {
            About(
                stringResource(
                    when (day.gap) {
                        HealthGap.NOT_WORN -> R.string.health_not_worn
                        HealthGap.NOT_HERE_YET -> R.string.health_not_here_yet
                        null -> R.string.night_missing_past
                    }
                )
            )
            return@Part
        }
        SleepNumbers(night, MaterialTheme.typography.titleLarge)
        val bar = night.bar
        SplitBar(
            listOf(bar.asleep to Palette.sleepLight, (bar.nap ?: 0.0) to Palette.sleepRem),
            ChartMark.barLarge,
            mark = bar.needed,
        )
        night.nap?.let {
            Caption(stringResource(R.string.sleep_with_nap, duration(it.toUInt())))
        }
    }
}

/** Good to go, with its colour */
@Composable
private fun SignalLine(level: SignalLevel) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(IconSize.inline).background(level.color, CircleShape))
        Text(stringResource(level.advice), style = MaterialTheme.typography.labelLarge)
    }
}

/** A check-in with its answers and [more] below its face. The pencil changes it. */
@Composable
private fun CheckInStory(
    part: CheckInPart,
    checkIn: CheckIn?,
    onOpenCheckIn: (CheckInPart) -> Unit,
    isLast: Boolean = false,
    more: @Composable () -> Unit = {},
) {
    val title = stringResource(part.title)
    Part(if (part == CheckInPart.MORNING) R.drawable.ic_sunrise else R.drawable.ic_smile, isLast) {
        PartTitle(
            title,
            hasButton = true,
            end = {
                val rating = checkIn?.rating?.toInt()
                if (rating != null) {
                    Text(
                        stringResource(RatingWords[rating - 1]),
                        Modifier.padding(end = Space.tight),
                        style = MaterialTheme.typography.labelLarge,
                    )
                    RatingFace(rating, IconSize.circle)
                }
                if (checkIn == null) {
                    TextButton({ onOpenCheckIn(part) }) {
                        Text(stringResource(R.string.check_in_add))
                    }
                } else {
                    IconButton({ onOpenCheckIn(part) }) {
                        Icon(
                            painterResource(R.drawable.ic_pencil),
                            stringResource(R.string.check_in_change_named, title),
                            Modifier.size(IconSize.small),
                            tint = Palette.accent,
                        )
                    }
                }
            },
        )
        if (checkIn == null) About(stringResource(R.string.check_in_none))
        more()
        checkIn?.pain?.let { pain ->
            val text = stringResource(pain.label)
            val place = checkIn.place
            Text(
                if (place == null) text else stringResource(R.string.pain_at, text, place),
                style = MaterialTheme.typography.bodyLarge,
            )
        }
        if (checkIn != null && checkIn.tags.isNotEmpty()) Tags(checkIn.tags)
        checkIn?.note?.let { About(it) }
    }
}

@Composable
private fun Tags(tags: List<String>) {
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        tags.forEach {
            Text(
                it,
                Modifier.background(Palette.ground, CircleShape)
                    .padding(horizontal = Space.gap, vertical = Space.tight),
                style = MaterialTheme.typography.labelLarge,
            )
        }
    }
}

@Composable
private fun DonePart(done: HealthDone, onClick: () -> Unit) {
    val activity = done.activity
    Part(activity.sport.icon(), onClick = onClick) {
        PartTitle(
            done.plan.title(activity),
            mark = { EffortMark(done.plan) },
            end = {
                done.started?.let { Caption(it.short(), Modifier.padding(end = Space.gap)) }
                Chevron()
            },
        )
        val sizes = activity.sizes()
        if (sizes.isNotEmpty()) {
            Text(sizes.joinToString(DOT), style = MaterialTheme.typography.labelLarge)
        }
        val load =
            done.load?.let {
                stringResource(
                    R.string.health_load_of,
                    stringResource(R.string.signal_number, it.roundToInt()),
                )
            }
        val about = listOfNotNull(done.plan.text(), load)
        if (about.isNotEmpty()) Caption(about.joinToString(DOT))
        done.zones?.let {
            EffortBar(it)
            EffortKeys(it)
        }
    }
}

/** A workout that was done without the watch. */
@Composable
private fun MarkedPart(workout: PlanWorkout) {
    Part(workout.draft.kind.icon) {
        PartTitle(
            workout.title(),
            mark = { if (workout.hasEffort) EffortIcon(workout.draft.isHard) },
            end = {},
        )
        Caption(stringResource(R.string.plan_outcome_marked))
    }
}
