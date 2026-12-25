package de.hugin.app.ui.checkins

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.GarminState
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.duration
import de.hugin.app.ui.settings.GarminConnectButton
import de.hugin.app.ui.settings.garminConnectOpener
import de.hugin.app.ui.settings.syncLine
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.MorningSignal
import de.hugin.bridge.NormalRange
import de.hugin.bridge.SignalLevel
import de.hugin.bridge.SignalMeasure
import de.hugin.bridge.SignalReading
import de.hugin.bridge.SyncTrigger
import de.hugin.bridge.dayAt
import java.time.LocalDateTime

/** The colour in one row with its word, and [text] below it. */
@Composable
fun SignalRow(level: SignalLevel, text: String?, end: @Composable () -> Unit = {}) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(IconSize.small).background(level.color, CircleShape))
        Column(Modifier.weight(1f).semantics(mergeDescendants = true) {}) {
            Text(stringResource(level.text), style = MaterialTheme.typography.titleMedium)
            text?.let { About(it) }
        }
        end()
    }
}

/**
 * The colour with the values that stand out, and all of them beside their normal range on a tap.
 */
@Composable
fun SignalView(signal: MorningSignal) {
    var showsAll by rememberSaveable { mutableStateOf(false) }
    val (measured, missing) = signal.readings.partition { it.value != null }
    val (flagged, normal) = measured.partition { it.flagged }
    Column {
        SignalRow(signal.level, text = null)
        flagged.forEach { Reading(it, signal.level.color) }
        Appearing(showsAll) {
            Column {
                normal.forEach { Reading(it, signal.level.color) }
                if (missing.isNotEmpty()) {
                    val names = missing.map { stringResource(it.measure.label) }
                    Caption(stringResource(R.string.signal_missing, names.joinToString()))
                }
            }
        }
        if (!showsAll && normal.size + missing.size > 0) {
            TextButton({ showsAll = true }, contentPadding = PaddingValues()) {
                Text(stringResource(R.string.signal_show_all))
            }
        }
    }
}

/** Slept 5 h 10. HRV 38 ms, normally 46 ms or more. Null when nothing stands out. */
@Composable
fun MorningSignal.reasons(): String? {
    val sentences = readings.mapNotNull { reading ->
        val value = reading.value?.takeIf { reading.flagged } ?: return@mapNotNull null
        val measure = reading.measure
        val normal = reading.normal?.let { measure.text(it) }
        when {
            measure == SignalMeasure.SLEEP_MINUTES ->
                stringResource(R.string.signal_slept, measure.text(value))
            normal == null ->
                stringResource(
                    R.string.signal_reason_short,
                    stringResource(measure.label),
                    measure.text(value),
                )
            else ->
                stringResource(
                    R.string.signal_reason,
                    stringResource(measure.label),
                    measure.text(value),
                    normal,
                )
        }
    }
    return sentences.takeIf { it.isNotEmpty() }?.joinToString(" ")
}

@Composable
private fun Reading(reading: SignalReading, flag: Color) {
    val value = reading.value ?: return
    Row(
        Modifier.fillMaxWidth().padding(top = Space.gap).semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                stringResource(reading.measure.label),
                style = MaterialTheme.typography.bodyLarge,
            )
            Text(
                rangeText(reading),
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (reading.flagged) Box(Modifier.size(IconSize.inline).background(flag, CircleShape))
        Text(
            reading.measure.text(value),
            textAlign = TextAlign.End,
            style = MaterialTheme.typography.titleMedium,
        )
    }
}

@Composable
private fun rangeText(reading: SignalReading): String {
    val range =
        reading.normal?.let { reading.measure.text(it) }
            ?: return stringResource(R.string.signal_normal_unknown)
    return stringResource(
        when {
            !reading.flagged -> R.string.signal_normal
            reading.isHigh -> R.string.signal_high
            else -> R.string.signal_low
        },
        range,
    )
}

/** 6 h 00 or more, up to 57 bpm or 45 to 62 ms */
@Composable
private fun SignalMeasure.text(normal: NormalRange): String? {
    val low = normal.low
    val high = normal.high?.let { text(it) }
    return when {
        // The unit stands once.
        low != null && high != null ->
            stringResource(R.string.signal_between, low.toInt().toString(), high)
        low != null -> stringResource(R.string.signal_from, text(low))
        high != null -> stringResource(R.string.signal_up_to, high)
        else -> null
    }
}

@Composable
private fun SignalMeasure.text(value: UInt): String =
    when (this) {
        SignalMeasure.SLEEP_MINUTES -> duration(value)
        SignalMeasure.HRV -> stringResource(R.string.signal_ms, value.toInt())
        SignalMeasure.RESTING_HEART_RATE -> stringResource(R.string.signal_bpm, value.toInt())
        SignalMeasure.SLEEP_SCORE,
        SignalMeasure.BODY_BATTERY -> stringResource(R.string.signal_number, value.toInt())
    }

@get:StringRes
private val SignalMeasure.label: Int
    get() =
        when (this) {
            SignalMeasure.SLEEP_MINUTES -> R.string.sleep
            SignalMeasure.SLEEP_SCORE -> R.string.signal_sleep_score
            SignalMeasure.HRV -> R.string.health_hrv
            SignalMeasure.RESTING_HEART_RATE -> R.string.health_resting_hr
            SignalMeasure.BODY_BATTERY -> R.string.signal_battery
        }

val SignalLevel.color: Color
    get() =
        when (this) {
            SignalLevel.GREEN -> Palette.signalGreen
            SignalLevel.AMBER -> Palette.signalAmber
            SignalLevel.RED -> Palette.signalRed
        }

/** Good to go, Take it easy or Tired today */
@get:StringRes
val SignalLevel.advice: Int
    get() =
        when (this) {
            SignalLevel.GREEN -> R.string.plan_good_to_go
            SignalLevel.AMBER -> R.string.plan_careful
            SignalLevel.RED -> R.string.plan_tired
        }

@get:StringRes
private val SignalLevel.text: Int
    get() =
        when (this) {
            SignalLevel.GREEN -> R.string.signal_green
            SignalLevel.AMBER -> R.string.signal_amber
            SignalLevel.RED -> R.string.signal_red
        }

/**
 * Says that last night has not arrived, with [more] beside it, buttons to open Garmin Connect and
 * to sync, and why that failed.
 */
@Composable
fun NightMissing(
    core: Core,
    garmin: Garmin,
    state: GarminState,
    now: LocalDateTime,
    more: @Composable RowScope.() -> Unit = {},
) {
    val status = core.query(now) { it.garminStatus(now) }?.value
    val problem = status?.let { syncLine(state, it, dayAt(now)) }?.takeIf { it.isError }
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                stringResource(R.string.night_missing),
                Modifier.weight(1f),
                style = MaterialTheme.typography.titleMedium,
            )
            more()
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.card)) {
            garminConnectOpener(garmin)?.let { GarminConnectButton(it) }
            TextButton(
                { garmin.sync(SyncTrigger.BUTTON) },
                enabled = !state.isSyncing,
                contentPadding = PaddingValues(),
            ) {
                Text(
                    stringResource(
                        if (state.isSyncing) R.string.garmin_syncing else R.string.garmin_sync
                    )
                )
            }
        }
        problem?.let {
            Text(
                it.text,
                Modifier.padding(bottom = Space.gap).semantics {
                    liveRegion = LiveRegionMode.Polite
                },
                color = Palette.error,
                style = MaterialTheme.typography.titleSmall,
            )
        }
    }
}
