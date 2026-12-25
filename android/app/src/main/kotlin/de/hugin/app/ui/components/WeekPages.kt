package de.hugin.app.ui.components

import java.time.LocalDate
import java.time.temporal.ChronoUnit

/** A Monday. The pages of a pager count weeks from here, so a new week moves none of them. */
private val FirstWeek = LocalDate.of(2001, 1, 1)

fun weekPage(day: LocalDate): Int = ChronoUnit.WEEKS.between(FirstWeek, day).toInt()

fun mondayOf(page: Int): LocalDate = FirstWeek.plusWeeks(page.toLong())

/** The same for days. */
fun dayPage(day: LocalDate): Int = ChronoUnit.DAYS.between(FirstWeek, day).toInt()

fun dayOf(page: Int): LocalDate = FirstWeek.plusDays(page.toLong())
