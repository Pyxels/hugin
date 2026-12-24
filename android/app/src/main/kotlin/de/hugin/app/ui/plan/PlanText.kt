package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.duration
import de.hugin.app.ui.short
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.PlanDateDraft
import de.hugin.bridge.PlanDateKind
import de.hugin.bridge.PlanHint
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.showPlanNumber
import java.time.LocalDate

@get:StringRes
val PlanWorkoutKind.label: Int
    get() =
        when (this) {
            PlanWorkoutKind.RUN -> R.string.plan_run
            PlanWorkoutKind.HIKE -> R.string.plan_hike
            PlanWorkoutKind.TOURING -> R.string.plan_touring
            PlanWorkoutKind.BIKE -> R.string.plan_bike
            PlanWorkoutKind.STRENGTH -> R.string.plan_strength
            PlanWorkoutKind.RACE -> R.string.plan_race
            PlanWorkoutKind.REST -> R.string.plan_rest
            PlanWorkoutKind.OTHER -> R.string.plan_other
        }

@get:DrawableRes
val PlanWorkoutKind.icon: Int
    get() =
        when (this) {
            PlanWorkoutKind.RUN -> R.drawable.ic_run
            PlanWorkoutKind.HIKE -> R.drawable.ic_steps
            PlanWorkoutKind.TOURING -> R.drawable.ic_mountain
            PlanWorkoutKind.BIKE -> R.drawable.ic_bike
            PlanWorkoutKind.STRENGTH -> R.drawable.ic_dumbbell
            PlanWorkoutKind.RACE -> R.drawable.ic_trophy
            PlanWorkoutKind.REST -> R.drawable.ic_moon
            PlanWorkoutKind.OTHER -> R.drawable.ic_pulse
        }

@get:StringRes
val PlanDateKind.label: Int
    get() =
        when (this) {
            PlanDateKind.RACE -> R.string.plan_race
            PlanDateKind.NO_RUNNING -> R.string.plan_no_running
            PlanDateKind.NOTE -> R.string.plan_only_note
        }

@get:DrawableRes
val PlanDateKind.icon: Int
    get() =
        when (this) {
            PlanDateKind.RACE -> R.drawable.ic_trophy
            PlanDateKind.NO_RUNNING -> R.drawable.ic_pause
            PlanDateKind.NOTE -> R.drawable.ic_book
        }

@get:StringRes
val PlanNumber.label: Int
    get() =
        when (this) {
            PlanNumber.WEEK_MINUTES -> R.string.plan_on_foot
            PlanNumber.WEEK_LONGEST -> R.string.plan_longest
            PlanNumber.WORKOUT_MINUTES -> R.string.plan_time
            PlanNumber.WORKOUT_DISTANCE -> R.string.plan_distance
            PlanNumber.WEEK_CLIMB,
            PlanNumber.WORKOUT_CLIMB -> R.string.plan_climb
        }

/** What the number is typed in. */
@get:StringRes
val PlanNumber.unit: Int
    get() =
        when (this) {
            PlanNumber.WEEK_MINUTES -> R.string.plan_unit_hours
            PlanNumber.WORKOUT_MINUTES -> R.string.plan_unit_minutes
            PlanNumber.WEEK_LONGEST,
            PlanNumber.WORKOUT_DISTANCE -> R.string.plan_unit_km
            PlanNumber.WEEK_CLIMB,
            PlanNumber.WORKOUT_CLIMB -> R.string.plan_unit_metres
        }

/** 7 h 30, 21.1 km or 1,250 m */
@Composable
fun PlanNumber.valueText(value: UInt): String =
    when (this) {
        PlanNumber.WEEK_MINUTES,
        PlanNumber.WORKOUT_MINUTES -> duration(value)
        PlanNumber.WEEK_LONGEST,
        PlanNumber.WORKOUT_DISTANCE ->
            stringResource(R.string.plan_km, showPlanNumber(this, value).short())
        PlanNumber.WEEK_CLIMB,
        PlanNumber.WORKOUT_CLIMB ->
            stringResource(R.string.plan_metres, showPlanNumber(this, value).short())
    }

/**
 * How far the plan is from the target: 1 h 20 less planned than the target. With [lacksSome], what
 * is planned has more than it says.
 */
@Composable
fun PlanNumber.offText(off: Int, lacksSome: Boolean): String =
    if (off < 0) {
        val less = if (lacksSome) R.string.plan_up_to_less else R.string.plan_less_than_target
        stringResource(less, valueText((-off).toUInt()))
    } else {
        stringResource(R.string.plan_more_than_target, valueText(off.toUInt()))
    }

@Composable
fun PlanHint.text(): String =
    when (this) {
        is PlanHint.MoreMinutes -> stringResource(R.string.plan_hint_minutes, percent.toInt())
        is PlanHint.MoreClimb -> stringResource(R.string.plan_hint_climb, percent.toInt())
        is PlanHint.NoLighterWeek ->
            pluralStringResource(R.plurals.plan_hint_no_lighter, weeks.toInt(), weeks.toInt())
    }

/** Hard, 50 min, 8.4 km, 120 m up */
@Composable
fun PlanWorkoutDraft.details(): List<String> =
    listOfNotNull(
        when {
            kind == PlanWorkoutKind.REST -> null
            isHard -> stringResource(R.string.plan_hard)
            else -> stringResource(R.string.plan_easy)
        }
    ) + sizes(minutes, distance, climb)

/** 50 min, 8.4 km, 120 m up */
@Composable
fun sizes(minutes: UInt?, distance: UInt?, climb: UInt?): List<String> =
    listOfNotNull(
        minutes?.let { PlanNumber.WORKOUT_MINUTES.valueText(it) },
        distance?.let { PlanNumber.WORKOUT_DISTANCE.valueText(it) },
        climb?.let { stringResource(R.string.plan_up, PlanNumber.WORKOUT_CLIMB.valueText(it)) },
    )

/** Race, 2 Jan to 3 Jan */
@Composable
fun PlanDateDraft.details(today: LocalDate): List<String> =
    listOf(stringResource(kind.label), range(firstDay, lastDay, today))

/** 28 Dec to 3 Jan, with the years that are not that of [today]; one day alone. */
@Composable
fun range(first: LocalDate, last: LocalDate, today: LocalDate): String {
    val isThisYear = first.year == today.year && last.year == today.year
    val end = if (isThisYear) last.dayAndMonth() else last.short()
    if (first == last) return end
    val start = if (first.year == last.year) first.dayAndMonth() else first.short()
    return stringResource(R.string.plan_range, start, end)
}

/** Today, Tomorrow, or Sat, 2 Jan */
@Composable
fun LocalDate.namedAhead(today: LocalDate): String =
    when {
        this == today -> stringResource(R.string.tab_today)
        this == today.plusDays(1) -> stringResource(R.string.day_tomorrow)
        year == today.year -> shortWithWeekday()
        else -> withWeekday()
    }
