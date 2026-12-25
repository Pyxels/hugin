package de.hugin.app.ui.settings

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.Loaded
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.theme.Palette
import de.hugin.bridge.GarminKeyHint
import java.time.LocalDate
import java.time.LocalDateTime

/** Says on Today and Health that the Garmin key needs attention. */
@Composable
fun GarminHintCard(hint: GarminKeyHint, onOpen: () -> Unit) {
    HuginCard(onClick = onOpen) {
        Text(hint.text(), style = MaterialTheme.typography.titleMedium)
        Text(
            stringResource(R.string.garmin_hint_about),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
    }
}

/** Why the key needs attention, null inside without a reason or a key. */
@Composable
fun Core.garminKeyHint(expiresOn: LocalDate?, now: LocalDateTime): Loaded<GarminKeyHint?>? =
    query(expiresOn, now) { hugin -> expiresOn?.let { hugin.garminKeyHint(it, now) } }

@Composable
fun GarminKeyHint.text(): String =
    when (this) {
        GarminKeyHint.Rejected -> stringResource(R.string.garmin_hint_rejected)
        GarminKeyHint.Expired -> stringResource(R.string.garmin_hint_expired)
        is GarminKeyHint.Expires ->
            if (days == 0u) stringResource(R.string.garmin_hint_expires_today)
            else pluralStringResource(R.plurals.garmin_hint_expires, days.toInt(), days.toInt())
    }
