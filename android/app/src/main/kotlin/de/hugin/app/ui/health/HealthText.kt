package de.hugin.app.ui.health

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.duration
import de.hugin.app.ui.long
import de.hugin.app.ui.short
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.HealthJudged
import de.hugin.bridge.HealthMeasure
import de.hugin.bridge.HealthOutside
import de.hugin.bridge.HealthRange
import de.hugin.bridge.HealthSide
import de.hugin.bridge.HealthStreak
import de.hugin.bridge.PlanGrowth
import java.time.LocalDate
import kotlin.math.abs
import kotlin.math.roundToInt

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

@get:StringRes
val HealthMeasure.label: Int
    get() =
        when (this) {
            HealthMeasure.LOAD -> R.string.health_load
            HealthMeasure.HRV -> R.string.health_hrv
            HealthMeasure.RESTING_HEART_RATE -> R.string.health_resting_hr
            HealthMeasure.SLEEP -> R.string.sleep
            HealthMeasure.SLEEP_SCORE -> R.string.signal_sleep_score
            HealthMeasure.BODY_BATTERY -> R.string.health_battery
        }

@get:DrawableRes
val HealthMeasure.icon: Int
    get() =
        when (this) {
            HealthMeasure.LOAD -> R.drawable.ic_run
            HealthMeasure.HRV -> R.drawable.ic_pulse
            HealthMeasure.RESTING_HEART_RATE -> R.drawable.ic_heart
            HealthMeasure.SLEEP,
            HealthMeasure.SLEEP_SCORE -> R.drawable.ic_moon
            HealthMeasure.BODY_BATTERY -> R.drawable.ic_battery
        }

/** 7 h 24, 61 ms, 52 or 1.18 */
@Composable
fun HealthMeasure.text(value: Double): String =
    when (this) {
        HealthMeasure.LOAD -> stringResource(R.string.health_load_value, value)
        HealthMeasure.HRV -> stringResource(R.string.signal_ms, value.roundToInt())
        HealthMeasure.SLEEP -> duration(value.roundToInt().toUInt())
        HealthMeasure.RESTING_HEART_RATE,
        HealthMeasure.SLEEP_SCORE,
        HealthMeasure.BODY_BATTERY -> stringResource(R.string.signal_number, value.roundToInt())
    }

/** An end of the normal range: 52, 6 h or 1.3 */
@Composable
fun HealthMeasure.ends(): (Double) -> String {
    val resources = LocalResources.current
    return { end ->
        when (this) {
            HealthMeasure.LOAD -> end.short()
            HealthMeasure.SLEEP -> resources.duration(end.roundToInt().toUInt())
            else -> end.roundToInt().toString()
        }
    }
}

/** 6 h or more, up to 56 or 52 to 68 */
@Composable
fun HealthMeasure.text(normal: HealthRange): String? {
    val ends = ends()
    val low = normal.low?.let(ends)
    val high = normal.high?.let(ends)
    return when {
        low != null && high != null -> stringResource(R.string.signal_between, low, high)
        low != null -> stringResource(R.string.signal_from, low)
        high != null -> stringResource(R.string.signal_up_to, high)
        else -> null
    }
}

/** Low for 3 days */
@Composable
fun HealthStreak.text(): String {
    val count = days.toInt()
    return pluralStringResource(
        when (side) {
            HealthSide.LOW -> R.plurals.health_low_for
            HealthSide.HIGH -> R.plurals.health_high_for
        },
        count,
        count,
    )
}

/** 16 below your usual, or how many times it. Null without one. */
@Composable
fun HealthJudged.offText(): String? {
    val load = value?.takeIf { measure == HealthMeasure.LOAD }
    if (load != null) return stringResource(R.string.plan_load_times, load)
    val off = off?.takeIf { it != 0.0 } ?: return null
    val size = measure.ends()(abs(off))
    return stringResource(
        if (off < 0) R.string.health_below_usual else R.string.health_above_usual,
        size,
    )
}

/** HRV, 44 ms, normally 52 to 68, low for 3 days */
@Composable
fun HealthJudged.spoken(): String =
    listOfNotNull(
            stringResource(measure.label),
            value?.let { measure.text(it) } ?: stringResource(R.string.health_no_data),
            normal?.let { measure.text(it) }?.let { stringResource(R.string.signal_normal, it) },
            streak?.text(),
        )
        .joinToString()

/** HRV low */
@Composable
fun HealthOutside.text(): String =
    stringResource(
        when (side) {
            HealthSide.LOW -> R.string.health_is_low
            HealthSide.HIGH -> R.string.health_is_high
        },
        stringResource(measure.label),
    )

/** 1 h 45 short, how much more it was than needed, or that it was enough */
@Composable
fun shortText(minutes: Long): String {
    if (minutes == 0L) return stringResource(R.string.health_enough)
    return stringResource(
        if (minutes < 0) R.string.health_more_amount else R.string.health_short_amount,
        duration(abs(minutes).toUInt()),
    )
}

/** Load too fast */
@get:StringRes
val PlanGrowth.loadText: Int
    get() =
        when (this) {
            PlanGrowth.STEADY -> R.string.health_load_steady
            PlanGrowth.RISING -> R.string.health_load_rising
            PlanGrowth.TOO_FAST -> R.string.health_load_too_fast
        }

/** Below each chart that ends today: its last day. */
@Composable
fun LocalDate.atEnd(today: LocalDate): String =
    if (this == today) stringResource(R.string.tab_today) else dayAndMonth()
