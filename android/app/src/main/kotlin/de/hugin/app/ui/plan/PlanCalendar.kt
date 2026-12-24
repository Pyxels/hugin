package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.CalendarDay
import de.hugin.app.ui.components.CalendarMonth
import de.hugin.app.ui.components.CalendarRoom
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LegendItem
import de.hugin.app.ui.components.MonthCalendar
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanBarPart
import de.hugin.bridge.PlanDateKind
import de.hugin.bridge.PlanMarkState
import de.hugin.bridge.PlanMonthDay
import de.hugin.bridge.PlanMonthWeek
import de.hugin.bridge.PlanWeekState
import java.time.LocalDate
import java.time.YearMonth

/** As many as the core gives a mark. */
private const val MARKS = 3

/** A race and a note. */
private const val DATES = 2

/** Under a day the bar of days off, then its dates, then its workouts. */
private val Room =
    CalendarRoom(
        under = ChartMark.barSmall + IconSize.small + ChartMark.dayMark + ChartMark.segmentGap * 5,
        below = ChartMark.segmentGap,
        beside = IconSize.inline + ChartMark.segmentGap * 2,
    )

/** The months of the plan, and below them what is on the [selected] day. */
@Composable
fun PlanCalendar(
    core: Core,
    selected: LocalDate,
    today: LocalDate,
    onSelect: (LocalDate) -> Unit,
    actions: PlanActions,
) {
    // Composed with its cards only: an empty column would forget how far it was scrolled.
    // The day before stays until the next one is read.
    val (day, done, state) =
        core
            .query(selected, today) {
                val week = it.planWeek(selected, today)
                val days = week.days.zip(it.planWeekActual(selected, today).days)
                val (day, done) = days.first { (day, _) -> day.day == selected }
                Triple(day, done, week.state)
            }
            ?.value ?: return
    Column(
        Modifier.fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        HuginCard {
            MonthCalendar(
                selected,
                today,
                onSelect,
                legend = { Legend() },
                last = LastDay,
                room = Room,
                // What is below always belongs to the month above it.
                onTurned = { month ->
                    val isThisMonth = month == YearMonth.from(today)
                    onSelect(if (isThisMonth) today else month.atDay(1))
                },
            ) { month ->
                val first = month.atDay(1)
                val loaded = core.query(first, today) { it.planMonth(first, today) }?.value
                val race = painterResource(PlanDateKind.RACE.icon)
                val note = painterResource(PlanDateKind.NOTE.icon)
                CalendarMonth(
                    List(month.lengthOfMonth()) {
                        val day = loaded?.days?.getOrNull(it)
                        CalendarDay(day?.label().orEmpty(), Palette.text, isEnabled = true) {
                            if (day != null) marks(day, race, note)
                        }
                    },
                    loaded?.weeks.orEmpty().map { week -> { BesideWeek(week) } },
                )
            }
        }
        val isInPlan = state is PlanWeekState.InPlan
        key(day.day) {
            DayCard(
                day,
                done,
                isInPlan,
                today,
                actions,
                none = stringResource(R.string.plan_day_empty),
                onAdd = null,
            )
        }
        if (!isInPlan) {
            Caption(
                stringResource(
                    if (state is PlanWeekState.NoPlan) R.string.plan_no_weeks else R.string.plan_gap
                ),
                Modifier.padding(horizontal = Space.card),
            )
        }
        AddButton(
            canAddWorkout = isInPlan,
            onAddDate = { actions.onOpen(PlanSheet.Date(null, day.day)) },
            onAddWorkout = { actions.onOpen(PlanSheet.Workout(null, day.day)) },
        )
        OutlinedButton(
            { actions.onShowWeek(day.day) },
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(stringResource(R.string.plan_open_week))
        }
    }
}

/** Offers what can be added, or adds a key date at once if it can be nothing else. */
@Composable
private fun AddButton(canAddWorkout: Boolean, onAddDate: () -> Unit, onAddWorkout: () -> Unit) {
    var isChoosing by remember { mutableStateOf(false) }
    Box {
        Button(
            { if (canAddWorkout) isChoosing = true else onAddDate() },
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(stringResource(if (canAddWorkout) R.string.plan_add else R.string.plan_date_new))
        }
        DropdownMenu(isChoosing, { isChoosing = false }) {
            AddItem(R.drawable.ic_trophy, R.string.plan_date) {
                isChoosing = false
                onAddDate()
            }
            AddItem(R.drawable.ic_run, R.string.plan_workout) {
                isChoosing = false
                onAddWorkout()
            }
        }
    }
}

@Composable
private fun AddItem(@DrawableRes icon: Int, @StringRes text: Int, onClick: () -> Unit) {
    DropdownMenuItem(
        text = { Text(stringResource(text), style = MaterialTheme.typography.bodyLarge) },
        onClick = onClick,
        leadingIcon = {
            Icon(
                painterResource(icon),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = Palette.muted,
            )
        },
    )
}

/** Race, City Run; Run, Hard, Done */
@Composable
private fun PlanMonthDay.label(): String {
    val dates = dates.map {
        val kind = it.draft.kind
        val word = if (kind == PlanDateKind.NOTE) R.string.plan_note else kind.label
        stringResource(word) + ", " + it.draft.name
    }
    val workouts = workouts.map { workout ->
        val state =
            when (workout.state) {
                PlanMarkState.PLANNED -> null
                PlanMarkState.DONE -> R.string.plan_key_done
                PlanMarkState.NOT_DONE -> R.string.plan_outcome_not_done
                PlanMarkState.SKIPPED -> R.string.plan_outcome_skipped
            }
        listOfNotNull(
                workout.kind.label,
                R.string.plan_hard.takeIf { workout.isHard },
                state,
            )
            .map { stringResource(it) }
            .joinToString()
    }
    return (dates + workouts)
        .ifEmpty { listOf(stringResource(R.string.plan_day_empty)) }
        .joinToString("; ")
}

@Composable
private fun BesideWeek(week: PlanMonthWeek) {
    Column(verticalArrangement = Arrangement.spacedBy(ChartMark.segmentGap)) {
        if (week.isKey) WeekIcon(R.drawable.ic_star, stringResource(R.string.plan_key_week))
        if (week.isLighter) {
            WeekIcon(R.drawable.ic_arrow_down, stringResource(R.string.plan_lighter_week))
        }
    }
}

@Composable
private fun WeekIcon(@DrawableRes icon: Int, description: String?) {
    Icon(painterResource(icon), description, Modifier.size(IconSize.inline), tint = Palette.muted)
}

@Composable
private fun Legend() {
    val workout =
        @Composable { text: Int, isHard: Boolean, state: PlanMarkState ->
            LegendItem(stringResource(text)) {
                Canvas(Modifier.size(ChartMark.dayMark)) {
                    workoutMark(isHard, state, Offset.Zero, size.width)
                }
            }
        }
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        workout(R.string.plan_key_planned, false, PlanMarkState.PLANNED)
        workout(R.string.plan_key_done, false, PlanMarkState.DONE)
        workout(R.string.plan_outcome_not_done, false, PlanMarkState.NOT_DONE)
        workout(R.string.plan_hard, true, PlanMarkState.PLANNED)
        LegendItem(stringResource(R.string.plan_race)) { DateIcon(PlanDateKind.RACE) }
        LegendItem(stringResource(R.string.plan_note)) { DateIcon(PlanDateKind.NOTE) }
        LegendItem(stringResource(R.string.plan_no_running)) {
            Canvas(Modifier.size(IconSize.large, ChartMark.barSmall)) {
                bar(PlanBarPart(isStart = true, isEnd = true), size.height / 2)
            }
        }
        LegendItem(stringResource(R.string.plan_key_week)) { WeekIcon(R.drawable.ic_star, null) }
        LegendItem(stringResource(R.string.plan_lighter_week)) {
            WeekIcon(R.drawable.ic_arrow_down, null)
        }
    }
}

@Composable
private fun DateIcon(kind: PlanDateKind) {
    Icon(
        painterResource(kind.icon),
        contentDescription = null,
        Modifier.size(IconSize.small),
        tint = Palette.text,
    )
}

/**
 * What fills the [Room] of a day. The marks of each line are smaller on a narrow screen, so that
 * they fit beside each other in the frame.
 */
private fun DrawScope.marks(day: PlanMonthDay, race: Painter, note: Painter) {
    val gap = ChartMark.segmentGap.toPx()
    val room = size.width - 2 * ChartMark.line.toPx() - gap
    fun start(marks: Int, side: Float) = (size.width - marks * (side + gap) + gap) / 2
    day.bar?.let { bar(it, gap + ChartMark.barSmall.toPx() / 2) }

    var top = ChartMark.barSmall.toPx() + 2 * gap
    val icons = listOfNotNull(race.takeIf { day.hasRace }, note.takeIf { day.hasNote })
    val icon = minOf(IconSize.small.toPx(), room / DATES - gap)
    icons.forEachIndexed { i, painter ->
        translate(start(icons.size, icon) + i * (icon + gap), top) {
            with(painter) { draw(Size(icon, icon), colorFilter = ColorFilter.tint(Palette.text)) }
        }
    }
    // Right under the number if there is no date in between.
    if (icons.isNotEmpty()) top += IconSize.small.toPx() + gap

    val workouts = day.workouts.filter { it.hasMark }
    val mark = minOf(ChartMark.dayMark.toPx(), room / MARKS - gap)
    var at = Offset(start(workouts.size + if (day.hasMore) 1 else 0, mark), top)
    workouts.forEach {
        workoutMark(it.isHard, it.state, at, mark)
        at = at.copy(x = at.x + mark + gap)
    }
    if (day.hasMore) {
        val line = ChartMark.dayMarkLine.toPx()
        val center = at + Offset(mark / 2, mark / 2)
        val arm = mark / 2 - line / 2
        listOf(Offset(arm, 0f), Offset(0f, arm)).forEach {
            drawLine(Palette.muted, center - it, center + it, line, StrokeCap.Round)
        }
    }
}

/** A round or, if it is hard, a pointed mark: filled once done, struck out if not done. */
private fun DrawScope.workoutMark(
    isHard: Boolean,
    state: PlanMarkState,
    at: Offset,
    side: Float,
) {
    val line = ChartMark.dayMarkLine.toPx()
    val isDone = state == PlanMarkState.DONE
    val isNotDone = state == PlanMarkState.NOT_DONE || state == PlanMarkState.SKIPPED
    val color = if (isNotDone) Palette.outline else Palette.accent
    val style = if (isDone) Fill else Stroke(line, join = StrokeJoin.Round)
    val inset = if (isDone) 0f else line / 2
    if (isHard) {
        val triangle =
            Path().apply {
                moveTo(at.x + side / 2, at.y + inset)
                lineTo(at.x + side - inset, at.y + side - inset)
                lineTo(at.x + inset, at.y + side - inset)
                close()
            }
        drawPath(triangle, color, style = style)
    } else {
        drawCircle(color, side / 2 - inset, at + Offset(side / 2, side / 2), style = style)
    }
    if (isNotDone) {
        val start = at + Offset(line / 2, side - line / 2)
        drawLine(color, start, at + Offset(side - line / 2, line / 2), line, StrokeCap.Round)
    }
}

/** Across the whole width where it goes on, and round where it ends. */
private fun DrawScope.bar(part: PlanBarPart, y: Float) {
    val height = ChartMark.barSmall.toPx()
    val start = Offset(if (part.isStart) height else 0f, y)
    val end = Offset(size.width - if (part.isEnd) height else 0f, y)
    drawLine(Palette.outline, start, end, height)
    if (part.isStart) drawCircle(Palette.outline, height / 2, start)
    if (part.isEnd) drawCircle(Palette.outline, height / 2, end)
}
