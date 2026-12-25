package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.AppLocale
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.duration
import de.hugin.app.ui.long
import de.hugin.app.ui.short
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.PlanActivity
import de.hugin.bridge.PlanAmount
import de.hugin.bridge.PlanBar
import de.hugin.bridge.PlanBars
import de.hugin.bridge.PlanDateKind
import de.hugin.bridge.PlanHint
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanOnFoot
import de.hugin.bridge.PlanShare
import de.hugin.bridge.PlanWorkout
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.showPlanNumber
import java.time.LocalDate

/** Between words that stand next to each other. */
const val DOT = " \u00B7 "

@get:StringRes
val PlanWorkoutKind.label: Int
    get() =
        when (this) {
            PlanWorkoutKind.RUN -> R.string.plan_run
            PlanWorkoutKind.HIKE -> R.string.plan_hike
            PlanWorkoutKind.TOURING -> R.string.plan_touring
            PlanWorkoutKind.BIKE -> R.string.plan_bike
            PlanWorkoutKind.STRENGTH -> R.string.plan_strength
            PlanWorkoutKind.REST -> R.string.plan_rest
            PlanWorkoutKind.OTHER -> R.string.plan_other
        }

@get:DrawableRes
val PlanWorkoutKind.icon: Int
    get() =
        when (this) {
            PlanWorkoutKind.RUN -> R.drawable.ic_run
            PlanWorkoutKind.HIKE -> R.drawable.ic_mountain
            PlanWorkoutKind.TOURING -> R.drawable.ic_ski
            PlanWorkoutKind.BIKE -> R.drawable.ic_bike
            PlanWorkoutKind.STRENGTH -> R.drawable.ic_dumbbell
            PlanWorkoutKind.REST -> R.drawable.ic_moon
            PlanWorkoutKind.OTHER -> R.drawable.ic_more
        }

/** Whether it has the colour of the hours, which are those on foot. */
val PlanWorkoutKind.isOnFoot: Boolean
    get() = this == PlanWorkoutKind.RUN || this == PlanWorkoutKind.HIKE

/** Hard run, Long run or Strength */
@StringRes
fun workoutTitle(kind: PlanWorkoutKind, isHard: Boolean, isLong: Boolean): Int =
    when (kind) {
        PlanWorkoutKind.RUN ->
            when {
                isHard -> R.string.plan_run_hard
                isLong -> R.string.plan_run_long
                else -> R.string.plan_run_easy
            }
        PlanWorkoutKind.HIKE ->
            when {
                isHard -> R.string.plan_hike_hard
                isLong -> R.string.plan_hike_long
                else -> R.string.plan_hike
            }
        PlanWorkoutKind.TOURING -> if (isHard) R.string.plan_touring_hard else R.string.plan_touring
        PlanWorkoutKind.BIKE -> if (isHard) R.string.plan_ride_hard else R.string.plan_ride
        PlanWorkoutKind.STRENGTH ->
            if (isHard) R.string.plan_strength_hard else R.string.plan_strength
        PlanWorkoutKind.REST -> R.string.plan_rest
        PlanWorkoutKind.OTHER ->
            if (isHard) R.string.plan_other_hard else R.string.plan_other_workout
    }

@Composable
fun PlanWorkoutDraft.title(): String = stringResource(workoutTitle(kind, isHard, isLong = false))

@StringRes fun PlanWorkout.titleId(): Int = workoutTitle(draft.kind, draft.isHard, isLong)

/** The name of a race, else what it is. */
@Composable fun PlanWorkout.title(): String = race ?: stringResource(titleId())

/** hard run */
fun String.inside(): String = replaceFirstChar { it.lowercase(AppLocale) }

/** strength, hike and hard run */
@Composable
fun listed(all: List<String>): String =
    if (all.size < 2) all.joinToString()
    else stringResource(R.string.plan_and, all.dropLast(1).joinToString(), all.last())

/** easy run, 55 min */
@Composable fun PlanWorkout.inside(): String = if (race == null) withSize().inside() else withSize()

/** Easy run, 55 min */
@Composable
fun PlanWorkout.withSize(): String =
    listOfNotNull(title(), draft.minutes?.let { PlanNumber.WORKOUT_MINUTES.valueText(it) })
        .joinToString()

@get:StringRes
val PlanDateKind.label: Int
    get() =
        when (this) {
            PlanDateKind.RACE -> R.string.plan_race
            PlanDateKind.TIME_OFF -> R.string.plan_time_off
            PlanDateKind.NOTE -> R.string.plan_note
        }

/** Time off, up to tomorrow. One without a name of its own says so only once. */
@Composable
fun timeOffUntil(name: String, lastDay: LocalDate, today: LocalDate): String =
    stringResource(
        if (name == stringResource(R.string.plan_time_off)) R.string.plan_until
        else R.string.plan_time_off_until,
        lastDay.insideAhead(today),
    )

/** time off, hut tour */
@Composable
fun timeOffSpoken(name: String): String =
    stringResource(R.string.plan_time_off).let {
        if (name == it) it.inside() else stringResource(R.string.plan_time_off_named, name)
    }

@get:DrawableRes
val PlanDateKind.icon: Int
    get() =
        when (this) {
            PlanDateKind.RACE -> R.drawable.ic_flag
            PlanDateKind.TIME_OFF -> R.drawable.ic_suitcase
            PlanDateKind.NOTE -> R.drawable.ic_note
        }

@get:StringRes
val PlanNumber.label: Int
    get() =
        when (this) {
            PlanNumber.WEEK_MINUTES -> R.string.plan_on_foot
            PlanNumber.WEEK_LONGEST -> R.string.plan_longest
            PlanNumber.WEEK_DISTANCE -> R.string.plan_distance_on_foot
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
            PlanNumber.WEEK_DISTANCE,
            PlanNumber.WORKOUT_DISTANCE -> R.string.plan_unit_km
            PlanNumber.WEEK_CLIMB,
            PlanNumber.WORKOUT_CLIMB -> R.string.plan_unit_up
        }

/** The bar of what a week is measured in. */
fun PlanBars.of(number: PlanNumber): PlanBar =
    if (number == PlanNumber.WEEK_DISTANCE) distance else minutes

/** The goal for the hours of a week that is measured in km. */
@Composable
fun PlanBars.goalBeside(number: PlanNumber): String? =
    minutes.goal
        ?.takeIf { number == PlanNumber.WEEK_DISTANCE }
        ?.let { stringResource(R.string.plan_goal_beside, PlanNumber.WEEK_MINUTES.valueText(it)) }

/** 7 h 30, 21.1 km or 1,250 m */
@Composable
fun PlanNumber.valueText(value: UInt): String =
    when (this) {
        PlanNumber.WEEK_MINUTES,
        PlanNumber.WORKOUT_MINUTES -> duration(value)
        PlanNumber.WEEK_LONGEST,
        PlanNumber.WEEK_DISTANCE,
        PlanNumber.WORKOUT_DISTANCE ->
            stringResource(R.string.plan_km, showPlanNumber(this, value).short())
        PlanNumber.WEEK_CLIMB,
        PlanNumber.WORKOUT_CLIMB ->
            stringResource(R.string.plan_metres, showPlanNumber(this, value).short())
    }

/** At least 50 min, where some of it is not known. */
@Composable
fun PlanNumber.valueText(value: UInt, isLeast: Boolean): String =
    valueText(value).let {
        if (isLeast && value > 0u) stringResource(R.string.plan_at_least, it) else it
    }

@Composable fun PlanOnFoot.text(): String = number.valueText(amount, isLeast)

@Composable
fun PlanHint.text(): String =
    when (this) {
        is PlanHint.MoreMinutes -> stringResource(R.string.plan_hint_minutes, percent.toInt())
        is PlanHint.MoreClimb -> stringResource(R.string.plan_hint_climb, percent.toInt())
        is PlanHint.NoLighterWeek ->
            pluralStringResource(R.plurals.plan_hint_no_lighter, weeks.toInt(), weeks.toInt())
    }

/** 50 min, 8.4 km, 120 m up */
@Composable
fun sizes(minutes: UInt?, distance: UInt?, climb: UInt?): List<String> =
    listOfNotNull(
        minutes?.let { PlanNumber.WORKOUT_MINUTES.valueText(it) },
        distance?.let { PlanNumber.WORKOUT_DISTANCE.valueText(it) },
        climb?.let { stringResource(R.string.plan_up, PlanNumber.WORKOUT_CLIMB.valueText(it)) },
    )

@Composable fun PlanWorkoutDraft.sizes(): List<String> = sizes(minutes, distance, climb)

/** 48 min, 8.1 km, 60 m up */
@Composable fun PlanActivity.sizes(): List<String> = sizes(minutes, distance, climb)

@Composable fun PlanActivity.title(): String = name ?: stringResource(R.string.activity)

/** 35 min and 100 m up, or null for nothing. */
@Composable
fun PlanAmount.text(): String? {
    val sizes = sizes(minutes.takeIf { it > 0u }, distance = null, climb.takeIf { it > 0u })
    return when (sizes.size) {
        0 -> null
        1 -> sizes.first()
        else -> stringResource(R.string.plan_and, sizes.first(), sizes.last())
    }
}

/** 35 min from Tuesday added, or null for nothing */
@Composable
fun PlanShare.text(): String? {
    val amount = amount.text() ?: return null
    if (from.isEmpty()) return stringResource(R.string.plan_added, amount)
    val days = from.map { it.dayOfWeek.long() }
    return stringResource(
        R.string.plan_added_from,
        amount,
        if (days.size == 1) days.first()
        else stringResource(R.string.plan_and, days.dropLast(1).joinToString(), days.last()),
    )
}

/** What was planned of a workout that is shown otherwise. */
@Composable
fun PlanWorkout.plannedText(): String? {
    val planned = planned ?: return null
    if (isEased) {
        return planned.note?.let { stringResource(R.string.plan_planned_hard_note, it) }
            ?: stringResource(R.string.plan_planned_hard)
    }
    return stringResource(R.string.plan_planned_size, planned.sizes().joinToString(DOT))
}

/** Whether it was planned as hard and made easy. Its note is then for how hard it was. */
val PlanWorkout.isEased: Boolean
    get() = planned?.isHard == true && !draft.isHard

/** 28 to 30 Dec or 28 Dec to 3 Jan, with the years that are not that of [today]; one day alone. */
@Composable
fun range(first: LocalDate, last: LocalDate, today: LocalDate): String {
    val isThisYear = first.year == today.year && last.year == today.year
    val end = if (isThisYear) last.dayAndMonth() else last.short()
    if (first == last) return end
    val start =
        when {
            first.year != last.year -> first.short()
            first.month != last.month -> first.dayAndMonth()
            else -> first.dayOfMonth.toString()
        }
    return stringResource(R.string.plan_range, start, end)
}

@Composable
fun weekRange(monday: LocalDate, today: LocalDate): String =
    range(monday, monday.plusDays(6), today)

/** Today if it is in the week from [monday], else that. */
fun dayToShow(monday: LocalDate, today: LocalDate): LocalDate =
    if (today in monday..monday.plusDays(6)) today else monday

/** Today, Tomorrow, or Sat, 2 Jan */
@Composable
fun LocalDate.namedAhead(today: LocalDate): String =
    when {
        this == today -> stringResource(R.string.tab_today)
        this == today.plusDays(1) -> stringResource(R.string.day_tomorrow)
        year == today.year -> shortWithWeekday()
        else -> withWeekday()
    }

/** The same within a sentence: tomorrow, or Sat, 2 Jan */
@Composable
fun LocalDate.insideAhead(today: LocalDate): String =
    namedAhead(today).let { if (this <= today.plusDays(1)) it.inside() else it }

/** Today, Thursday or Saturday, 27 February */
@Composable
fun LocalDate.dayTitle(today: LocalDate): String =
    when {
        this == today -> stringResource(R.string.plan_today, dayOfWeek.long())
        year == today.year -> long()
        else -> withWeekday()
    }
