package de.hugin.app.ui.health

import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Claude
import de.hugin.app.ClaudeKey
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.AppLocale
import de.hugin.app.ui.checkins.advice
import de.hugin.app.ui.checkins.color
import de.hugin.app.ui.components.BandChart
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardTitle
import de.hugin.app.ui.components.DayLetters
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LinkRow
import de.hugin.app.ui.components.NeedBar
import de.hugin.app.ui.components.NeedBars
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.drawCross
import de.hugin.app.ui.components.inBand
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.long
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.ColumnLook
import de.hugin.app.ui.plan.DayBar
import de.hugin.app.ui.plan.WeekArrows
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.plan.listed
import de.hugin.app.ui.plan.weekRange
import de.hugin.app.ui.plan.word
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.app.ui.titleIn
import de.hugin.bridge.HealthDayLoad
import de.hugin.bridge.HealthGap
import de.hugin.bridge.HealthMeasure
import de.hugin.bridge.HealthMoment
import de.hugin.bridge.HealthOutside
import de.hugin.bridge.HealthOutsideDays
import de.hugin.bridge.HealthPoint
import de.hugin.bridge.HealthScale
import de.hugin.bridge.HealthSide
import de.hugin.bridge.HealthWeek
import de.hugin.bridge.HealthWeekDay
import de.hugin.bridge.HealthWeekRow
import de.hugin.bridge.PlanColumn
import de.hugin.bridge.PlanColumnPart
import de.hugin.bridge.PlanPartState
import de.hugin.bridge.SignalLevel
import java.time.LocalDate
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

/** Training and recovery of a week beside each other, and the last four weeks. */
@Composable
fun HealthWeekScreen(
    core: Core,
    claude: Claude,
    moment: HealthMoment,
    onBack: () -> Unit,
    onOpenDay: (LocalDate) -> Unit,
    onOpenValue: (HealthMeasure) -> Unit,
    onReview: (week: LocalDate) -> Unit,
) {
    val today = moment.today
    val pager = rememberPagerState(weekPage(today)) { weekPage(today) + 1 }
    val monday = mondayOf(pager.currentPage)
    val shown = core.query(monday, moment) { it.healthWeek(monday, moment) }?.value
    val claudeState by claude.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    fun turnTo(page: Int) {
        scope.launch { pager.animateScrollToPage(page, animationSpec = Motion.change()) }
    }
    Scaffold { padding ->
        if (shown == null || claudeState == null) return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(vertical = Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            val sides = Modifier.padding(horizontal = Space.screen)
            Box(sides) { SubHeader(stringResource(R.string.health_week), onBack) }
            Box(Modifier.semantics { isTraversalGroup = true }) {
                HorizontalPager(pager, key = { it }, verticalAlignment = Alignment.Top) { page ->
                    val first = mondayOf(page)
                    val read = core.query(first, moment) { it.healthWeek(first, moment) }?.value
                    // There at once when coming back, or the screen would forget how far it was
                    // scrolled.
                    val week = read ?: shown.takeIf { it.monday == first }
                    Box(sides) {
                        if (week != null) DaysCard(week, today, onOpenDay, onOpenValue)
                    }
                }
                WeekArrows(
                    // The week it is on its way to, after several fast taps.
                    onTurn = { turnTo((pager.targetPage + it).coerceAtMost(weekPage(today))) },
                    sides.padding(horizontal = Space.gap).padding(top = Space.gap).semantics {
                        isTraversalGroup = true
                        traversalIndex = -1f
                    },
                    hasNext = pager.targetPage < weekPage(today),
                )
            }
            Column(sides, verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                WeeksCard(shown.weeks, monday) { turnTo(weekPage(it)) }
                if (claudeState?.key == ClaudeKey.STORED) {
                    HuginCard(
                        contentPadding =
                            PaddingValues(horizontal = Space.card, vertical = Space.tight)
                    ) {
                        LinkRow(R.drawable.ic_coach, stringResource(R.string.coach_review)) {
                            onReview(monday)
                        }
                    }
                }
            }
        }
    }
}

/** The bars of the load, with room for its number above them. */
private val LoadLook =
    ColumnLook(ChartMark.weekWidth, WeekMark.height, WeekMark.corner, WeekMark.cap)

/** The days of a week as columns, or where these are too narrow as a chart for each value. */
@Composable
private fun DaysCard(
    week: HealthWeek,
    today: LocalDate,
    onOpenDay: (LocalDate) -> Unit,
    onOpenValue: (HealthMeasure) -> Unit,
) {
    val label = ChartMark.weekLabel * LocalDensity.current.fontScale
    HuginCard(contentPadding = PaddingValues(Space.gap)) {
        WeekTitle(week, today)
        BoxWithConstraints {
            // The longest words of a column have to fit.
            val words = listOf(stringResource(R.string.health_signal_red), "0:00", "000")
            val measurer = rememberTextMeasurer()
            val style = MaterialTheme.typography.labelLarge
            val widest = words.maxOf { measurer.measure(it, style).size.width }
            val needed = with(LocalDensity.current) { widest.toDp() }
            if (isLargeFont() || (maxWidth - label) / WEEK_DAYS < needed) {
                Charts(week, today, onOpenDay, onOpenValue)
            } else {
                Columns(week, today, label, onOpenDay, onOpenValue)
            }
        }
    }
}

private const val WEEK_DAYS = 7

/** Which week it is, and what stands out in it. The arrows lie beside it. */
@Composable
private fun WeekTitle(week: HealthWeek, today: LocalDate) {
    val range = weekRange(week.monday, today)
    val isThisWeek = today in week.monday..week.monday.plusDays(6)
    val about =
        listOfNotNull(week.growth?.let { stringResource(it.loadText) }) +
            week.outside.map { it.text() }
    Column(
        Modifier.fillMaxWidth()
            .padding(horizontal = Space.touchTarget)
            .heightIn(min = Space.touchTarget)
            .semantics(mergeDescendants = true) { heading() },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            if (isThisWeek) stringResource(R.string.plan_this_week_range, range) else range,
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.titleMedium,
        )
        if (about.isNotEmpty()) {
            Text(
                about.joinToString(),
                color = Palette.muted,
                textAlign = TextAlign.Center,
                style = MaterialTheme.typography.titleSmall,
            )
        }
    }
}

/** HRV low on Friday, or on how many days */
@Composable
private fun HealthOutsideDays.text(): String {
    val what = HealthOutside(measure, side).text()
    val count = days.size
    return if (count > 2) pluralStringResource(R.plurals.health_on_days, count, what, count)
    else stringResource(R.string.health_on, what, listed(days.map { it.dayOfWeek.long() }))
}

@Composable
private fun Columns(
    week: HealthWeek,
    today: LocalDate,
    label: Dp,
    onOpenDay: (LocalDate) -> Unit,
    onOpenValue: (HealthMeasure) -> Unit,
) {
    val days = week.days
    Box {
        // A tap on a column opens its day, wherever it is.
        Row(Modifier.matchParentSize()) {
            Spacer(Modifier.width(label))
            days.forEach { day ->
                val description = day.spoken(today)
                Box(
                    Modifier.weight(1f)
                        .fillMaxHeight()
                        .clip(MaterialTheme.shapes.small)
                        .clickable(enabled = day.day <= today, role = Role.Button) {
                            onOpenDay(day.day)
                        }
                        .semantics { contentDescription = description }
                )
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            WeekRow(label, HealthMeasure.LOAD, null, onOpenValue) { LoadBars(days) }
            WeekRow(
                label,
                HealthMeasure.SLEEP,
                stringResource(R.string.health_needed),
                onOpenValue,
            ) {
                Column {
                    DayCells(days) { day ->
                        day.sleep?.let { Number(it.clock()) }
                    }
                    NeedBars(days.map { NeedBar(it.short, it.gap) }, ChartMark.needs)
                }
            }
            WeekRow(
                label,
                HealthMeasure.HRV,
                week.hrvNormal?.let { HealthMeasure.HRV.text(it) },
                onOpenValue,
            ) {
                WeekLine(days.map { it.hrv }, week.hrvScale, HealthMeasure.HRV)
            }
            WeekRow(
                label,
                HealthMeasure.RESTING_HEART_RATE,
                week.heartRateNormal?.let { HealthMeasure.RESTING_HEART_RATE.text(it) },
                onOpenValue,
            ) {
                WeekLine(
                    days.map { it.heartRate },
                    week.heartRateScale,
                    HealthMeasure.RESTING_HEART_RATE,
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    stringResource(R.string.health_signal),
                    Modifier.width(label),
                    style = MaterialTheme.typography.labelLarge,
                )
                DayCells(days) { SignalMark(it) }
            }
            Row(Modifier.clearAndSetSemantics {}) {
                Spacer(Modifier.width(label))
                DayCells(days) {
                    Number(
                        it.day.dayOfWeek.short(),
                        if (it.day == today) Palette.text else Palette.muted,
                    )
                }
            }
        }
    }
}

/** The name of a value, which opens it over time, and its days. */
@Composable
private fun WeekRow(
    label: Dp,
    measure: HealthMeasure,
    about: String?,
    onOpen: (HealthMeasure) -> Unit,
    days: @Composable () -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(
            Modifier.width(label)
                .clip(RoundedCornerShape(Radius.barEnd))
                .clickable(role = Role.Button) { onOpen(measure) }
                .heightIn(min = Space.touchTarget)
                .semantics(mergeDescendants = true) {},
            verticalArrangement = Arrangement.Center,
        ) {
            Text(
                stringResource(
                    if (measure == HealthMeasure.RESTING_HEART_RATE)
                        R.string.health_resting_hr_short
                    else measure.label
                ),
                style = MaterialTheme.typography.labelLarge,
            )
            about?.let { Caption(it) }
        }
        // The days say it all.
        Box(Modifier.weight(1f).clearAndSetSemantics {}) { days() }
    }
}

@Composable
private fun DayCells(days: List<HealthWeekDay>, content: @Composable (HealthWeekDay) -> Unit) {
    Row(Modifier.fillMaxWidth().clearAndSetSemantics {}, verticalAlignment = Alignment.Bottom) {
        days.forEach { Box(Modifier.weight(1f), Alignment.BottomCenter) { content(it) } }
    }
}

@Composable
private fun Number(text: String, color: Color = Palette.text) {
    Text(
        text,
        color = color,
        fontWeight = FontWeight.Bold,
        maxLines = 1,
        overflow = TextOverflow.Visible,
        softWrap = false,
        style = MaterialTheme.typography.bodySmall,
    )
}

/** 7:24, for a column has no room for more. */
private fun Double.clock(): String {
    val minutes = roundToInt()
    return String.format(AppLocale, "%d:%02d", minutes / 60, minutes % 60)
}

@Composable
private fun LoadBars(days: List<HealthWeekDay>) {
    val isLarge = isLargeFont()
    DayCells(days) { day ->
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Space.tight),
        ) {
            val training = day.training
            val load = training.load
            if (load != null) Number(load.roundToInt().toString())
            else if (training.isRest && !isLarge)
                Number(stringResource(R.string.plan_rest), Palette.muted)
            DayBar(training.column(), LoadLook)
        }
    }
}

/** As Training draws a day that is done, but as high as its load. */
private fun HealthDayLoad.column() =
    PlanColumn(
        day = day,
        parts =
            parts.map {
                PlanColumnPart(
                    workout = null,
                    kind = it.kind,
                    isHard = it.isHard,
                    isRace = false,
                    isLong = false,
                    state = PlanPartState.DONE,
                    minutes = 0u,
                    isGuess = true,
                    metres = null,
                    share = it.share,
                    movedShare = 0.0,
                )
            },
        isLeast = false,
        race = null,
        timeOff = null,
        note = null,
        minutes = null,
        metres = null,
    )

@Composable
private fun WeekLine(points: List<HealthPoint>, scale: HealthScale?, measure: HealthMeasure) {
    if (scale == null) {
        Spacer(Modifier.height(Space.touchTarget))
        return
    }
    val text = measure.ends()
    // Next to each other, large numbers have no room.
    val isLarge = isLargeFont()
    BandChart(
        points.map { it.inBand() },
        scale,
        ChartMark.weekLine * LocalDensity.current.fontScale,
        number = { point -> point.value?.takeIf { point.isOutside || !isLarge }?.let(text) },
    )
}

@get:StringRes
private val SignalLevel.word: Int
    get() =
        when (this) {
            SignalLevel.GREEN -> R.string.health_signal_green
            SignalLevel.AMBER -> R.string.health_signal_amber
            SignalLevel.RED -> R.string.health_signal_red
        }

/** The colour with its word, or a cross without the watch. */
@Composable
private fun SignalMark(day: HealthWeekDay) {
    val level = day.signal
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        if (level != null) {
            Box(Modifier.size(IconSize.inline).background(level.color, CircleShape))
            Number(
                stringResource(level.word),
                if (level == SignalLevel.GREEN) Palette.muted else Palette.text,
            )
        } else if (day.gap == HealthGap.NOT_WORN) {
            Canvas(Modifier.size(IconSize.inline)) { drawCross(center) }
            Number("")
        }
    }
}

/** Friday, 19 February, load 28, slept 7 h, 30 min short, HRV 50 ms, low, take it easy */
@Composable
private fun HealthWeekDay.spoken(today: LocalDate): String {
    val load = training.load
    return listOfNotNull(
            day.titleIn(today),
            if (load != null)
                stringResource(
                    R.string.health_load_of,
                    stringResource(R.string.signal_number, load.roundToInt()),
                )
            else stringResource(R.string.plan_rest).takeIf { training.isRest },
            sleep?.let {
                stringResource(
                    R.string.health_named_value,
                    stringResource(R.string.sleep),
                    HealthMeasure.SLEEP.text(it),
                )
            },
            short?.let { shortText(it.minutes) },
            hrv.spoken(HealthMeasure.HRV),
            heartRate.spoken(HealthMeasure.RESTING_HEART_RATE),
            signal?.let { stringResource(it.advice) },
            stringResource(R.string.health_not_worn).takeIf { gap == HealthGap.NOT_WORN },
        )
        .joinToString()
}

@Composable
private fun HealthPoint.spoken(measure: HealthMeasure): String? {
    val value = measure.text(value ?: return null)
    val name = stringResource(measure.label)
    val side =
        when (outside) {
            HealthSide.LOW -> R.string.health_low
            HealthSide.HIGH -> R.string.health_high
            null -> null
        }
    return listOfNotNull(
            stringResource(R.string.health_named_value, name, value),
            side?.let { stringResource(it) },
        )
        .joinToString()
}

/** Each value over the whole width, with the days below that open. */
@Composable
private fun Charts(
    week: HealthWeek,
    today: LocalDate,
    onOpenDay: (LocalDate) -> Unit,
    onOpenValue: (HealthMeasure) -> Unit,
) {
    val days = week.days
    Column(verticalArrangement = Arrangement.spacedBy(Space.card)) {
        val load = week.load?.let { stringResource(R.string.signal_number, it.roundToInt()) }
        WeekChart(
            HealthMeasure.LOAD,
            load?.let { stringResource(R.string.health_of_week, it) },
            days,
            today,
            onOpenValue,
        ) {
            LoadBars(days)
        }
        WeekChart(
            HealthMeasure.SLEEP,
            week.short?.let { shortText(it) },
            days,
            today,
            onOpenValue,
        ) {
            NeedBars(days.map { NeedBar(it.short, it.gap) }, ChartMark.needs)
        }
        WeekChart(
            HealthMeasure.HRV,
            week.hrvNormal
                ?.let { HealthMeasure.HRV.text(it) }
                ?.let { stringResource(R.string.signal_normal, it) },
            days,
            today,
            onOpenValue,
        ) {
            WeekLine(days.map { it.hrv }, week.hrvScale, HealthMeasure.HRV)
        }
        WeekChart(
            HealthMeasure.RESTING_HEART_RATE,
            week.heartRateNormal
                ?.let { HealthMeasure.RESTING_HEART_RATE.text(it) }
                ?.let { stringResource(R.string.signal_normal, it) },
            days,
            today,
            onOpenValue,
        ) {
            WeekLine(
                days.map { it.heartRate },
                week.heartRateScale,
                HealthMeasure.RESTING_HEART_RATE,
            )
        }
        Column {
            days
                .filter { it.day <= today }
                .forEach { day -> DayRow(day, today) { onOpenDay(day.day) } }
        }
    }
}

@Composable
private fun WeekChart(
    measure: HealthMeasure,
    about: String?,
    days: List<HealthWeekDay>,
    today: LocalDate,
    onOpen: (HealthMeasure) -> Unit,
    chart: @Composable () -> Unit,
) {
    val name = stringResource(measure.label)
    val description = listOfNotNull(name, about).joinToString()
    Column(
        Modifier.clip(RoundedCornerShape(Radius.barEnd))
            .clickable(role = Role.Button) { onOpen(measure) }
            .clearAndSetSemantics { contentDescription = description },
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        Text(name, style = MaterialTheme.typography.titleMedium)
        about?.let { Caption(it) }
        chart()
        DayLetters(days.map { it.day }, strong = today)
    }
}

@Composable
private fun DayRow(day: HealthWeekDay, today: LocalDate, onClick: () -> Unit) {
    val description = day.spoken(today)
    val level = day.signal
    Row(
        Modifier.fillMaxWidth()
            .clip(MaterialTheme.shapes.small)
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .clearAndSetSemantics { contentDescription = description },
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            day.day.dayOfWeek.long(),
            Modifier.weight(1f),
            style = MaterialTheme.typography.bodyLarge,
        )
        if (level != null) {
            Box(Modifier.size(IconSize.inline).background(level.color, CircleShape))
            Text(stringResource(level.word), style = MaterialTheme.typography.labelLarge)
        } else if (day.gap == HealthGap.NOT_WORN) {
            Canvas(Modifier.size(IconSize.inline)) { drawCross(center) }
        }
        Chevron()
    }
}

/** The last weeks as rows. A tap turns to one of them. */
@Composable
private fun WeeksCard(
    weeks: List<HealthWeekRow>,
    monday: LocalDate,
    onPick: (LocalDate) -> Unit,
) {
    HuginCard(contentPadding = PaddingValues(Space.gap)) {
        Box(Modifier.padding(start = Space.tight, top = Space.tight, end = Space.tight)) {
            CardTitle(
                stringResource(R.string.health_weeks),
                stringResource(R.string.health_nights_average),
            )
        }
        BoxWithConstraints {
            val font = LocalDensity.current.fontScale
            val isNarrow = isLargeFont() || maxWidth < ChartMark.weeks * font
            Column {
                if (!isNarrow) {
                    WeekCells(
                        { Caption(stringResource(R.string.health_week_of)) },
                        { Caption(stringResource(R.string.health_load)) },
                        { Caption(stringResource(R.string.sleep)) },
                        { Caption(stringResource(R.string.health_hrv)) },
                        { Caption(stringResource(R.string.health_signal_green)) },
                    )
                }
                weeks.forEach { row ->
                    WeekOfFour(row, isShown = row.monday == monday, isNarrow) {
                        onPick(row.monday)
                    }
                }
            }
        }
    }
}

/** The columns of the table: each as wide in every row. */
@Composable
private fun WeekCells(
    week: @Composable () -> Unit,
    load: @Composable () -> Unit,
    sleep: @Composable () -> Unit,
    hrv: @Composable () -> Unit,
    good: @Composable () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.tight).clearAndSetSemantics {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f)) { week() }
        Box(Modifier.weight(LOAD_WEIGHT)) { load() }
        Box(Modifier.weight(1f), Alignment.CenterEnd) { sleep() }
        Box(Modifier.weight(HRV_WEIGHT), Alignment.CenterEnd) { hrv() }
        Box(Modifier.weight(1f), Alignment.CenterEnd) { good() }
    }
}

private const val LOAD_WEIGHT = 1.8f
private const val HRV_WEIGHT = 0.6f

@Composable
private fun WeekOfFour(
    row: HealthWeekRow,
    isShown: Boolean,
    isNarrow: Boolean,
    onClick: () -> Unit,
) {
    val load =
        row.load?.let { stringResource(R.string.signal_number, it.roundToInt()) }
            ?: stringResource(R.string.health_dash)
    val sleep = row.sleep?.let { HealthMeasure.SLEEP.text(it) }
    val hrv = row.hrv?.let { stringResource(R.string.signal_number, it.roundToInt()) }
    val good =
        if (row.signals == 0u) null
        else
            stringResource(
                R.string.health_count_of,
                row.good.toString(),
                row.signals.toString(),
            )
    val dash = stringResource(R.string.health_dash)
    val loadText = stringResource(R.string.health_load_of, load)
    val nights =
        listOfNotNull(
            sleep?.let {
                stringResource(R.string.health_named_value, stringResource(R.string.sleep), it)
            },
            hrv?.let {
                stringResource(R.string.health_named_value, stringResource(R.string.health_hrv), it)
            },
            good?.let { stringResource(R.string.health_good_of, it) },
        )
    val day = row.monday.dayAndMonth()
    val description =
        (listOf(stringResource(R.string.plan_week_spoken, day), loadText) + nights).joinToString()
    val weight = if (isShown) FontWeight.ExtraBold else null
    val value = MaterialTheme.typography.labelLarge
    Column(
        Modifier.fillMaxWidth()
            .clip(MaterialTheme.shapes.small)
            .background(if (isShown) Palette.ground else Color.Transparent)
            .selectable(isShown, role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight)
            .clearAndSetSemantics { contentDescription = description },
        verticalArrangement = Arrangement.Center,
    ) {
        if (isNarrow) {
            StartAndEnd(
                Modifier.fillMaxWidth().padding(horizontal = Space.tight),
                end = { Text(loadText, style = value) },
            ) {
                Text(day, fontWeight = weight, style = MaterialTheme.typography.bodyLarge)
            }
            Caption(nights.joinToString(), Modifier.padding(horizontal = Space.tight))
        } else {
            WeekCells(
                {
                    Text(
                        day,
                        color = if (isShown) Palette.text else Palette.muted,
                        fontWeight = weight,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                },
                {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(Space.tight),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        // The highest leaves room for its number.
                        val share = row.loadShare.toFloat() * BAR_SHARE
                        if (share > 0) {
                            Box(
                                Modifier.fillMaxWidth(share)
                                    .height(IconSize.small)
                                    .background(Palette.accent, RoundedCornerShape(Radius.barEnd))
                            )
                        }
                        Text(load, maxLines = 1, softWrap = false, style = value)
                    }
                },
                { Text(sleep ?: dash, style = value) },
                { Text(hrv ?: dash, style = value) },
                { Text(good ?: dash, style = value) },
            )
        }
    }
}

private const val BAR_SHARE = 0.62f
