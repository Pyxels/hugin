package de.hugin.app.ui.coach

import androidx.annotation.DrawableRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.plan.icon
import de.hugin.app.ui.plan.label
import de.hugin.app.ui.plan.namedAhead
import de.hugin.app.ui.plan.onAnyDay
import de.hugin.app.ui.plan.range
import de.hugin.app.ui.plan.text
import de.hugin.app.ui.plan.valueText
import de.hugin.app.ui.short
import de.hugin.app.ui.targets.goalPercentText
import de.hugin.app.ui.targets.rateText
import de.hugin.app.ui.targets.text
import de.hugin.bridge.CoachChange
import de.hugin.bridge.PlanDateChange
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanTypicalWeekChange
import de.hugin.bridge.PlanTypicalWorkoutChange
import de.hugin.bridge.PlanWeekChange
import de.hugin.bridge.PlanWeekDraft
import de.hugin.bridge.PlanWeekSource
import de.hugin.bridge.PlanWeekSums
import de.hugin.bridge.PlanWorkoutChange
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import java.time.LocalDate

/** A word or number of a card, as it is now and as it would be. One of them can be missing. */
class Part(val before: String?, val after: String?) {
    val isChanged = before != after
}

/** Parts next to each other, behind what they are about. */
class Line(val label: String?, val parts: List<Part>)

/** One change of a card. */
class CardRow(@DrawableRes val icon: Int?, val lines: List<Line>)

/** How many changes a card shows beside its picture. */
private const val MOST_ROWS = 6

/** What the picture of the week cannot show, and the details: all that is counted and moved. */
@Composable
fun CoachChange.rows(today: LocalDate): Pair<List<CardRow>, List<CardRow>> =
    when (this) {
        is CoachChange.Goal -> listOf(row()) to listOf()
        is CoachChange.Unreadable -> listOf<CardRow>() to listOf()
        is CoachChange.Plan -> {
            val pictured = preview.pictures.firstOrNull()?.monday
            val (hinted, changed) = preview.weeks.partition { it.isOnlyHinted }
            val (hidden, shown) = preview.workouts.partition { it.isProposed && !it.isPictured }
            val rows =
                preview.weeks.mapNotNull { it.goals(today, isPictured = it.monday == pictured) } +
                    hidden.map { it.row(today) } +
                    preview.dates.map { it.row(today) } +
                    preview.typicalWeeks.flatMap { week -> week.workouts.map { it.row(week) } }
            rows.take(MOST_ROWS) to
                rows.drop(MOST_ROWS) +
                    shown.map { it.row(today) } +
                    changed.mapNotNull { it.sums(today) } +
                    hinted.mapNotNull { it.hints(today) }
        }
    }

/** How [text] of something changes. What is new or removed as a whole has no changes in it. */
@Composable
private fun <T : Any> part(before: T?, after: T?, text: @Composable (T) -> String?): Part =
    Part((before ?: after)?.let { text(it) }, (after ?: before)?.let { text(it) })

private fun line(label: String?, vararg parts: Part): Line? =
    parts
        .filter { it.before != null || it.after != null }
        .takeIf { it.isNotEmpty() }
        ?.let { Line(label, it) }

@Composable
private fun mark(before: Any?, after: Any?): String? =
    when {
        before == null -> stringResource(R.string.coach_card_new)
        after == null -> stringResource(R.string.coach_card_removed)
        else -> null
    }

@Composable
private fun CoachChange.Goal.row(): CardRow {
    val limit = limit?.let { stringResource(it.text) }
    return CardRow(
        R.drawable.ic_flame,
        listOfNotNull(
            line(
                mark(before, after),
                part(before, after) { goalPercentText(it.goal, it.weeklyPercent) },
            ),
            line(
                stringResource(R.string.target_daily_mean),
                part(before, after) { stringResource(R.string.food_kcal, it.kcal.toDouble()) },
            ),
            line(null, part(before, after) { rateText(it.weeklyKg) }),
            line(null, Part(limit, limit)),
        ),
    )
}

/** Its goals and marks, null if they stay. Its picture has the hours when it [isPictured]. */
@Composable
private fun PlanWeekChange.goals(today: LocalDate, isPictured: Boolean): CardRow? {
    val before = before?.draft
    val after = after?.draft
    @Composable
    fun field(label: String?, text: @Composable (PlanWeekDraft) -> String?): Line? {
        val part = part(before, after, text)
        return if (part.isChanged || before == null) line(label, part) else null
    }
    @Composable
    fun number(number: PlanNumber, of: (PlanWeekDraft) -> UInt?): Line? =
        field(stringResource(number.label)) { week -> of(week)?.let { number.valueText(it) } }
    val range = stringResource(R.string.coach_card_week, range(today))
    val lines =
        listOfNotNull(
            if (isPictured) null else number(PlanNumber.WEEK_MINUTES) { it.minutes },
            number(PlanNumber.WEEK_CLIMB) { it.climb },
            number(PlanNumber.WEEK_LONGEST) { it.longest },
            field(stringResource(R.string.plan_workouts_from)) {
                when (val source = it.source) {
                    is PlanWeekSource.Other -> source.id
                    is PlanWeekSource.Usual -> stringResource(R.string.plan_usual_week)
                    is PlanWeekSource.None -> null
                }
            },
            field(stringResource(R.string.plan_phase)) { it.phase },
            field(null) { week -> stringResource(R.string.plan_big_week).takeIf { week.isKey } },
            field(null) { week ->
                stringResource(R.string.plan_easy_week).takeIf { week.isLighter }
            },
            field(stringResource(R.string.plan_note)) { it.note },
        )
    if (lines.isEmpty() && before != null && after != null) return null
    return CardRow(
        R.drawable.ic_today,
        listOfNotNull(line(mark(before, after), Part(range, range))) + lines,
    )
}

/** What is done and planned in it then adds up to. */
@Composable
private fun PlanWeekChange.sums(today: LocalDate): CardRow? {
    val sums =
        line(
            stringResource(R.string.coach_card_sums, range(today)),
            sums?.let { size ->
                part(size.before, size.after) { size.number.valueText(it) }
            } ?: Part(null, null),
            part(before, after) { week ->
                week.climb
                    .takeIf { it > 0u }
                    ?.let { stringResource(R.string.plan_up, PlanNumber.WEEK_CLIMB.valueText(it)) }
            },
        )
    val longest =
        line(
            stringResource(R.string.plan_longest),
            part(before, after) { week ->
                week.longest.takeIf { it > 0u }?.let { PlanNumber.WEEK_LONGEST.valueText(it) }
            },
        )
    return CardRow(null, listOfNotNull(sums, longest, hints(null)))
}

private val PlanWeekChange.isOnlyHinted: Boolean
    get() {
        val sums = { week: PlanWeekSums? -> week?.copy(hints = emptyList()) }
        return before?.hints != after?.hints && sums(before) == sums(after)
    }

@Composable
private fun PlanWeekChange.hints(today: LocalDate): CardRow? =
    hints(range(today))?.let { CardRow(null, listOf(it)) }

/** Those it then has, and those that go. One that says something else is a change. */
@Composable
private fun PlanWeekChange.hints(label: String?): Line? {
    val old = before?.hints.orEmpty()
    val new = after?.hints.orEmpty()
    val gone = old.filter { hint -> new.none { it::class == hint::class } }
    val parts =
        new.map { hint ->
            val text = hint.text()
            Part(text.takeIf { hint in old }, text)
        } + gone.map { Part(it.text(), null) }
    return line(label, *parts.toTypedArray())
}

@Composable
private fun PlanWeekChange.range(today: LocalDate): String =
    range(monday, monday.plusDays(6), today)

@Composable
private fun PlanWorkoutChange.row(today: LocalDate): CardRow {
    val lines =
        workoutLines(
            before,
            after,
            part(before, after) { it.day.namedAhead(today) },
            Part(null, null),
        )
    return CardRow((after ?: before)?.kind?.icon, lines)
}

@Composable
private fun PlanTypicalWorkoutChange.row(week: PlanTypicalWeekChange): CardRow {
    val long = stringResource(R.string.plan_long)
    val name =
        stringResource(
            if (week.isNew) R.string.coach_card_in_new_typical else R.string.coach_card_in_typical,
            week.name,
        )
    val old = before?.onAnyDay()
    val new = after?.onAnyDay()
    val lines =
        workoutLines(
            old,
            new,
            part(before, after) { it.weekday.short() },
            part(before, after) { workout -> long.takeIf { workout.isLong } },
        )
    return CardRow(
        (new ?: old)?.kind?.icon,
        lines + Line(null, listOf(Part(name, name))),
    )
}

/** Its day and kind, how hard and long it is, and its note if there is one. */
@Composable
private fun workoutLines(
    before: PlanWorkoutDraft?,
    after: PlanWorkoutDraft?,
    day: Part,
    long: Part,
): List<Line> {
    @Composable
    fun size(number: PlanNumber, of: (PlanWorkoutDraft) -> UInt?): Part =
        part(before, after) { workout -> of(workout)?.let { number.valueText(it) } }
    return listOfNotNull(
        line(mark(before, after), day, part(before, after) { stringResource(it.kind.label) }),
        line(
            null,
            long,
            part(before, after) {
                when {
                    it.kind == PlanWorkoutKind.REST -> null
                    it.isHard -> stringResource(R.string.plan_hard)
                    else -> stringResource(R.string.plan_easy)
                }
            },
            size(PlanNumber.WORKOUT_MINUTES) { it.minutes },
            size(PlanNumber.WORKOUT_DISTANCE) { it.distance },
            part(before, after) { workout ->
                workout.climb?.let {
                    stringResource(R.string.plan_up, PlanNumber.WORKOUT_CLIMB.valueText(it))
                }
            },
        ),
        line(null, part(before, after) { it.note }),
    )
}

@Composable
private fun PlanDateChange.row(today: LocalDate): CardRow =
    CardRow(
        (after ?: before)?.kind?.icon,
        listOfNotNull(
            line(mark(before, after), part(before, after) { it.name }),
            line(
                null,
                part(before, after) { stringResource(it.kind.label) },
                part(before, after) { range(it.firstDay, it.lastDay, today) },
            ),
            line(null, part(before, after) { it.note }),
        ),
    )
