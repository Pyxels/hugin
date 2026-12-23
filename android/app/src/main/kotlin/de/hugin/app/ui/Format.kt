package de.hugin.app.ui

import java.time.DayOfWeek
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.Locale

val AppLocale: Locale = Locale.UK

private val DayAndMonth = DateTimeFormatter.ofPattern("EEEE, d MMMM", AppLocale)
private val DayMonthYear = DateTimeFormatter.ofPattern("d MMM yyyy", AppLocale)
private val WeekdayDayMonthYear = DateTimeFormatter.ofPattern("EEE, d MMM yyyy", AppLocale)

/** Wednesday, 23 December */
fun LocalDate.long(): String = format(DayAndMonth)

/** 23 Dec 2026 */
fun LocalDate.short(): String = format(DayMonthYear)

/** Wed, 23 Dec 2026 */
fun LocalDate.withWeekday(): String = format(WeekdayDayMonthYear)

/** M */
fun DayOfWeek.letter(): String = getDisplayName(TextStyle.NARROW, AppLocale)

/** Mon */
fun DayOfWeek.short(): String = getDisplayName(TextStyle.SHORT, AppLocale)

/** Monday */
fun DayOfWeek.long(): String = getDisplayName(TextStyle.FULL, AppLocale)

fun Double.oneDecimal(): String = String.format(AppLocale, "%.1f", this)
