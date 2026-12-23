package de.hugin.app.ui.health

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.long
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.withWeekday
import java.time.LocalDate

/** Today, Yesterday, Monday, or Wed, 23 Dec */
@Composable
fun LocalDate.named(today: LocalDate): String =
    when {
        this == today -> stringResource(R.string.tab_today)
        this == today.minusDays(1) -> stringResource(R.string.day_yesterday)
        this < today && this > today.minusDays(7) -> dayOfWeek.long()
        year == today.year -> shortWithWeekday()
        else -> withWeekday()
    }

/** Says [none] only when it [isFetched]. */
@Composable
fun noneText(isFetched: Boolean, @StringRes none: Int): String =
    stringResource(if (isFetched) none else R.string.health_not_fetched)

/** 7 h 05, or 25 min */
@Composable
fun duration(minutes: UInt): String {
    val total = minutes.toInt()
    return if (total < 60) stringResource(R.string.duration_minutes, total)
    else stringResource(R.string.duration_hours, total / 60, total % 60)
}
