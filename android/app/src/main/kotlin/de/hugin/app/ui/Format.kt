package de.hugin.app.ui

import de.hugin.bridge.dayAt
import java.text.DecimalFormat
import java.text.DecimalFormatSymbols
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.Month
import java.time.YearMonth
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.Locale

val AppLocale: Locale = Locale.UK

private val Symbols = DecimalFormatSymbols(AppLocale)
private val DayAndMonth = DateTimeFormatter.ofPattern("EEEE, d MMMM", AppLocale)
private val ShortDayAndMonth = DateTimeFormatter.ofPattern("d MMM", AppLocale)
private val DayAndLongMonth = DateTimeFormatter.ofPattern("d MMMM", AppLocale)
private val DayMonthYear = DateTimeFormatter.ofPattern("d MMM yyyy", AppLocale)
private val DayAndTime = DateTimeFormatter.ofPattern("d MMM yyyy, HH:mm", AppLocale)
private val HourMinute = DateTimeFormatter.ofPattern("HH:mm", AppLocale)
private val MonthYear = DateTimeFormatter.ofPattern("MMMM yyyy", AppLocale)
private val ShortMonthYear = DateTimeFormatter.ofPattern("MMM yyyy", AppLocale)
private val WeekdayDayMonth = DateTimeFormatter.ofPattern("EEE, d MMM", AppLocale)
private val WeekdayDayMonthYear = DateTimeFormatter.ofPattern("EEE, d MMM yyyy", AppLocale)

/** Wednesday, 23 December */
fun LocalDate.long(): String = format(DayAndMonth)

/** Wed, 23 Dec */
fun LocalDate.shortWithWeekday(): String = format(WeekdayDayMonth)

/** 23 December */
fun LocalDate.dayAndLongMonth(): String = format(DayAndLongMonth)

/** 23 December, or 23 Dec 2025 when that is another year than [today]'s */
fun LocalDate.dayAndLongMonth(today: LocalDate): String =
    if (year == today.year) dayAndLongMonth() else short()

/** 23 Dec */
fun LocalDate.dayAndMonth(): String = format(ShortDayAndMonth)

/** 23 Dec 2026 */
fun LocalDate.short(): String = format(DayMonthYear)

/** 23 Dec 2026, 14:05, from UTC milliseconds */
fun dayAndTime(millis: Long): String =
    Instant.ofEpochMilli(millis).atZone(ZoneId.systemDefault()).format(DayAndTime)

/** 14:05 when it was [today], also after midnight, else like [dayAndTime] */
fun timeOrDay(millis: Long, today: LocalDate): String {
    val at = Instant.ofEpochMilli(millis).atZone(ZoneId.systemDefault()).toLocalDateTime()
    return if (dayAt(at) == today) at.toLocalTime().short() else dayAndTime(millis)
}

/** 14:05 */
fun LocalTime.short(): String = format(HourMinute)

/** December 2026 */
fun YearMonth.long(): String = format(MonthYear)

/** Dec 2026 */
fun YearMonth.short(): String = format(ShortMonthYear)

/** December */
fun Month.long(): String = getDisplayName(TextStyle.FULL_STANDALONE, AppLocale)

/** Dec */
fun Month.short(): String = getDisplayName(TextStyle.SHORT, AppLocale)

/** Wed, 23 Dec 2026 */
fun LocalDate.withWeekday(): String = format(WeekdayDayMonthYear)

/** Wednesday, 23 December, or Tue, 23 Dec 2025 when that is another year than [today]'s */
fun LocalDate.titleIn(today: LocalDate): String = if (year == today.year) long() else withWeekday()

/** M */
fun DayOfWeek.letter(): String = getDisplayName(TextStyle.NARROW, AppLocale)

/** Mon */
fun DayOfWeek.short(): String = getDisplayName(TextStyle.SHORT, AppLocale)

/** Monday */
fun DayOfWeek.long(): String = getDisplayName(TextStyle.FULL, AppLocale)

fun Double.oneDecimal(): String = String.format(AppLocale, "%.1f", this)

/** 1,250 or 0.5, with at most two decimals. */
fun Double.short(): String = DecimalFormat("#,##0.##", Symbols).format(this)

/** Like [short], as it is typed. */
fun Double.asInput(): String = DecimalFormat("0.##", Symbols).format(this)
