package de.hugin.app.ui.habits

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.long
import de.hugin.app.ui.short
import de.hugin.bridge.HabitIcon
import de.hugin.bridge.HabitKind
import de.hugin.bridge.HabitSchedule
import java.time.DayOfWeek

val WorkingDays = DayOfWeek.entries.take(5)

@Composable
fun HabitSchedule.text(): String =
    when (this) {
        is HabitSchedule.Daily -> stringResource(R.string.habit_daily)
        is HabitSchedule.Weekdays ->
            when {
                days == WorkingDays -> stringResource(R.string.habit_working_days)
                days.size == 1 -> days.single().long()
                else -> days.joinToString { it.short() }
            }
        is HabitSchedule.TimesAWeek ->
            pluralStringResource(R.plurals.habit_times_a_week, times.toInt(), times.toInt())
        is HabitSchedule.EveryDays ->
            pluralStringResource(R.plurals.habit_every_days, days.toInt(), days.toInt())
    }

/** 4 of 10 pages; null for a yes/no habit. */
@Composable
fun HabitKind.amountText(amount: UInt): String? =
    when (this) {
        is HabitKind.YesNo -> null
        is HabitKind.Count ->
            stringResource(R.string.habit_count_amount, amount.toInt(), target.toInt(), unit)
        is HabitKind.Timed ->
            stringResource(R.string.habit_minutes_amount, amount.toInt(), minutes.toInt())
    }

@get:DrawableRes
val HabitIcon.drawable: Int
    get() =
        when (this) {
            HabitIcon.CHECK -> R.drawable.ic_habits
            HabitIcon.BOOK -> R.drawable.ic_book
            HabitIcon.RUN -> R.drawable.ic_run
            HabitIcon.STEPS -> R.drawable.ic_steps
            HabitIcon.DUMBBELL -> R.drawable.ic_dumbbell
            HabitIcon.HEART -> R.drawable.ic_heart
            HabitIcon.MOON -> R.drawable.ic_moon
            HabitIcon.WATER -> R.drawable.ic_water
            HabitIcon.FOOD -> R.drawable.ic_food
            HabitIcon.COOKIE -> R.drawable.ic_cookie
            HabitIcon.PENCIL -> R.drawable.ic_pencil
            HabitIcon.MUSIC -> R.drawable.ic_music
        }

@get:StringRes
val HabitIcon.label: Int
    get() =
        when (this) {
            HabitIcon.CHECK -> R.string.icon_check
            HabitIcon.BOOK -> R.string.icon_book
            HabitIcon.RUN -> R.string.icon_run
            HabitIcon.STEPS -> R.string.icon_steps
            HabitIcon.DUMBBELL -> R.string.icon_dumbbell
            HabitIcon.HEART -> R.string.icon_heart
            HabitIcon.MOON -> R.string.icon_moon
            HabitIcon.WATER -> R.string.icon_water
            HabitIcon.FOOD -> R.string.icon_food
            HabitIcon.COOKIE -> R.string.icon_cookie
            HabitIcon.PENCIL -> R.string.icon_pencil
            HabitIcon.MUSIC -> R.string.icon_music
        }
