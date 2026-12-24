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
import java.time.LocalDate

/** The colour with its word, then every value beside its normal range. */
@Composable
fun SignalView(signal: MorningSignal) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
        Row(
            Modifier.semantics(mergeDescendants = true) {},
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(IconSize.mark).background(signal.level.color, CircleShape))
            Column {
                Text(
                    stringResource(signal.level.word),
                    style = MaterialTheme.typography.titleLarge,
                )
                Text(
                    stringResource(signal.level.about),
                    color = Palette.muted,
                    style = MaterialTheme.typography.titleSmall,
                )
            }
        }
        val (measured, missing) = signal.readings.partition { it.value != null }
        measured.sortedByDescending { it.flagged }.forEach { Reading(it, signal.level.color) }
        if (missing.isNotEmpty()) {
            val names = missing.map { stringResource(it.measure.label) }
            Text(
                stringResource(R.string.signal_missing, names.joinToString()),
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}

@Composable
private fun Reading(reading: SignalReading, flag: Color) {
    val value = reading.value ?: return
    Row(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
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

private val SignalLevel.color: Color
    get() =
        when (this) {
            SignalLevel.GREEN -> Palette.signalGreen
            SignalLevel.AMBER -> Palette.signalAmber
            SignalLevel.RED -> Palette.signalRed
        }

@get:StringRes
private val SignalLevel.word: Int
    get() =
        when (this) {
            SignalLevel.GREEN -> R.string.signal_green
            SignalLevel.AMBER -> R.string.signal_amber
            SignalLevel.RED -> R.string.signal_red
        }

@get:StringRes
private val SignalLevel.about: Int
    get() =
        when (this) {
            SignalLevel.GREEN -> R.string.signal_green_about
            SignalLevel.AMBER -> R.string.signal_amber_about
            SignalLevel.RED -> R.string.signal_red_about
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
    today: LocalDate,
    more: @Composable RowScope.() -> Unit = {},
) {
    val status = core.query(today) { it.garminStatus(today) }?.value
    val problem = status?.let { syncLine(state, it, today) }?.takeIf { it.isError }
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
