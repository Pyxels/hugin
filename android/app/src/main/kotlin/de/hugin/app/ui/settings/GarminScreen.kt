package de.hugin.app.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.GarminState
import de.hugin.app.NewKey
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.DayPicker
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.dayAndTime
import de.hugin.app.ui.short
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.timeOrDay
import de.hugin.bridge.GarminImport
import de.hugin.bridge.GarminKeyHint
import de.hugin.bridge.GarminProblem
import de.hugin.bridge.GarminStatus
import de.hugin.bridge.KeyValidity
import de.hugin.bridge.SyncTrigger
import de.hugin.bridge.garminKeyExpiry
import de.hugin.bridge.syncIntervals
import java.time.LocalDate

/** The key, the sync and how far the import of the history is. */
@Composable
fun GarminScreen(core: Core, garmin: Garmin, today: LocalDate, onBack: () -> Unit) {
    val status = core.query(today) { it.garminStatus(today) }?.value
    val state by garmin.state.collectAsStateWithLifecycle()
    GroupScreen(
        stringResource(R.string.garmin),
        onBack,
        isLoaded = status != null && state != null,
    ) {
        state?.let { state -> status?.let { Cards(core, garmin, state, it, today) } }
    }
}

/** How the sync and the key are, for the list of the settings. Null until it is read. */
@Composable
fun garminLine(core: Core, state: GarminState, today: LocalDate): GroupLine? {
    val status = core.query(today) { it.garminStatus(today) }?.value
    val hint = core.garminKeyHint(state.expiresOn, today)
    if (status == null || hint == null) return null
    val line = syncLine(state, status, today)
    val attention = hint.value?.text()?.takeUnless { state.isSyncing || line.isError }
    return attention?.let { GroupLine(it, isError = true) } ?: line
}

/** The last sync, or why it failed. */
@Composable
fun syncLine(
    state: GarminState,
    status: GarminStatus,
    today: LocalDate,
    isRejectionShown: Boolean = false,
): GroupLine {
    val syncedAt = status.syncedAt
    val problem = status.problem
    val error =
        when {
            state.isKeyUnreadable -> stringResource(R.string.key_line_unreadable)
            state.expiresOn == null || state.isSyncing -> null
            state.syncError != null -> stringResource(R.string.garmin_line_failed)
            problem == GarminProblem.KeyRejected && isRejectionShown ->
                stringResource(R.string.garmin_line_failed)
            else -> problem?.line()
        }
    val text =
        when {
            error != null -> error
            state.expiresOn == null -> stringResource(R.string.garmin_no_key)
            state.isSyncing -> stringResource(R.string.garmin_syncing)
            syncedAt == null -> stringResource(R.string.garmin_never_synced)
            else -> stringResource(R.string.garmin_synced, timeOrDay(syncedAt, today))
        }
    return GroupLine(text, isError = error != null)
}

@Composable
private fun GarminProblem.line(): String =
    stringResource(
        when (this) {
            GarminProblem.Offline -> R.string.garmin_line_offline
            GarminProblem.KeyRejected -> R.string.garmin_hint_rejected
            GarminProblem.NotAnswering -> R.string.garmin_line_not_answering
            GarminProblem.SomeMissing -> R.string.garmin_line_some_missing
            is GarminProblem.TooManyRequests -> R.string.garmin_line_too_many_requests
        }
    )

@Composable
private fun Cards(
    core: Core,
    garmin: Garmin,
    state: GarminState,
    status: GarminStatus,
    today: LocalDate,
) {
    // Not saved: the typed key is not either.
    var entering by remember { mutableStateOf(false) }
    val onEnter = {
        garmin.clearNewKey()
        entering = true
    }
    if (state.expiresOn == null) {
        NoKeyCard(state.isKeyUnreadable, onEnter)
    } else {
        SyncCard(core, garmin, state, status)
        KeyCard(
            core,
            state.expiresOn,
            today,
            isRejectionShown = status.problem == GarminProblem.KeyRejected,
            onEnter,
            onExpiry = garmin::setExpiry,
            onRemove = garmin::removeKey,
        )
    }
    if (entering && state.newKey == NewKey.Saved) entering = false
    if (entering) {
        GarminKeySheet(
            state.newKey,
            today,
            onSave = { key, expiresOn -> garmin.save(key, expiresOn, today) },
            onClose = {
                entering = false
                garmin.clearNewKey()
            },
        )
    }
}

@Composable
private fun NoKeyCard(isUnreadable: Boolean, onEnter: () -> Unit) {
    HuginCard {
        Text(stringResource(R.string.garmin_no_key), style = MaterialTheme.typography.titleMedium)
        if (isUnreadable) ProblemText(stringResource(R.string.garmin_key_unreadable))
        About(stringResource(R.string.garmin_no_key_about))
        Button(
            onEnter,
            Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(stringResource(R.string.key_enter))
        }
    }
}

@Composable
private fun SyncCard(core: Core, garmin: Garmin, state: GarminState, status: GarminStatus) {
    HuginCard {
        val syncedAt = status.syncedAt
        Text(
            if (syncedAt == null) stringResource(R.string.garmin_never_synced)
            else stringResource(R.string.garmin_synced, dayAndTime(syncedAt)),
            style = MaterialTheme.typography.titleMedium,
        )
        ImportText(status.import, state.isSyncing)
        if (state.isSyncing) {
            LinearProgressIndicator(Modifier.padding(vertical = Space.tight).fillMaxWidth())
        } else {
            val problem =
                if (state.isKeyUnreadable) stringResource(R.string.garmin_key_unreadable)
                else state.syncError?.text() ?: status.problem?.text()
            problem?.let { ProblemText(it) }
        }
        Button(
            { garmin.sync(SyncTrigger.BUTTON) },
            Modifier.padding(vertical = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = !state.isSyncing,
        ) {
            Text(
                stringResource(
                    if (state.isSyncing) R.string.garmin_syncing else R.string.garmin_sync
                )
            )
        }
        About(stringResource(R.string.garmin_interval))
        PillPicker(syncIntervals(), status.syncInterval, { intervalText(it) }) { hours ->
            core.send { it.setSyncInterval(hours) }
        }
    }
}

@Composable
internal fun ProblemText(text: String) {
    Text(
        text,
        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        color = Palette.error,
        style = MaterialTheme.typography.bodyLarge,
    )
}

@Composable
private fun ImportText(import: GarminImport, isSyncing: Boolean) {
    when (import) {
        GarminImport.NotBegun -> {}
        is GarminImport.Reached ->
            About(
                stringResource(
                    if (isSyncing) R.string.garmin_importing else R.string.garmin_import_paused,
                    import.day.short(),
                )
            )
        GarminImport.Done -> About(stringResource(R.string.garmin_import_done))
    }
}

@Composable
private fun GarminProblem.text(): String =
    when (this) {
        GarminProblem.Offline -> stringResource(R.string.garmin_offline)
        GarminProblem.KeyRejected -> stringResource(R.string.garmin_key_rejected)
        GarminProblem.NotAnswering -> stringResource(R.string.garmin_not_answering)
        GarminProblem.SomeMissing -> stringResource(R.string.garmin_some_missing)
        is GarminProblem.TooManyRequests ->
            stringResource(R.string.garmin_too_many_requests, dayAndTime(until))
    }

@Composable
private fun intervalText(hours: UInt): String =
    if (hours == 0u) stringResource(R.string.garmin_interval_off)
    else stringResource(R.string.garmin_interval_hours, hours.toInt())

@Composable
private fun KeyCard(
    core: Core,
    expiresOn: LocalDate,
    today: LocalDate,
    isRejectionShown: Boolean,
    onEnter: () -> Unit,
    onExpiry: (LocalDate) -> Unit,
    onRemove: () -> Unit,
) {
    val hint = core.garminKeyHint(expiresOn, today)
    var removing by rememberSaveable { mutableStateOf(false) }
    var pickingDay by rememberSaveable { mutableStateOf(false) }
    HuginCard {
        StartAndEnd(
            Modifier.fillMaxWidth(),
            end = {
                TextButton({ pickingDay = true }) {
                    Text(stringResource(R.string.garmin_key_change_day))
                }
            },
        ) {
            Text(
                stringResource(R.string.garmin_key_valid_until, expiresOn.short()),
                style = MaterialTheme.typography.titleMedium,
            )
        }
        val shown = hint?.value?.takeUnless { it == GarminKeyHint.Rejected && isRejectionShown }
        shown?.let {
            Text(it.text(), color = Palette.error, style = MaterialTheme.typography.bodyLarge)
        }
        About(stringResource(R.string.key_about))
        Row(
            Modifier.padding(top = Space.gap),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            DeleteButton(stringResource(R.string.key_remove)) { removing = true }
            OutlinedButton(onEnter, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.key_new))
            }
        }
    }
    if (pickingDay) ExpiryPicker(expiresOn, today, onExpiry) { pickingDay = false }
    if (removing) {
        DeleteDialog(
            stringResource(R.string.garmin_key_remove_question),
            onDelete = onRemove,
            onClose = { removing = false },
            action = stringResource(R.string.key_remove),
        )
    }
}

/** Asks for a key and until when it is valid. */
@Composable
private fun GarminKeySheet(
    state: NewKey?,
    today: LocalDate,
    onSave: (key: String, expiresOn: LocalDate) -> Unit,
    onClose: () -> Unit,
) {
    var expiresOn by remember { mutableStateOf(garminKeyExpiry(KeyValidity.DAYS90, today)) }
    var pickingDay by remember { mutableStateOf(false) }
    // The key is saved with the day it was checked with.
    val isChecking = state == NewKey.Checking
    KeySheet(
        stringResource(R.string.garmin_key),
        stringResource(R.string.garmin_no_key_about),
        stringResource(R.string.garmin_key_checking),
        state,
        onSave = { onSave(it, expiresOn) },
        onClose,
    ) {
        StartAndEnd(
            Modifier.fillMaxWidth(),
            end = {
                TextButton({ pickingDay = true }, enabled = !isChecking) {
                    Text(expiresOn.short())
                }
            },
        ) {
            Text(
                stringResource(R.string.garmin_key_expiry),
                style = MaterialTheme.typography.bodyLarge,
            )
        }
        About(stringResource(R.string.garmin_key_expiry_about))
        PillPicker(
            KeyValidity.entries,
            KeyValidity.entries.find { garminKeyExpiry(it, today) == expiresOn },
            { it?.label().orEmpty() },
            enabled = !isChecking,
        ) {
            if (it != null) expiresOn = garminKeyExpiry(it, today)
        }
    }
    if (pickingDay) ExpiryPicker(expiresOn, today, { expiresOn = it }) { pickingDay = false }
}

@Composable
private fun ExpiryPicker(
    day: LocalDate,
    today: LocalDate,
    onPick: (LocalDate) -> Unit,
    onClose: () -> Unit,
) = DayPicker(day, last = null, onPick, onClose, first = today)

@Composable
private fun KeyValidity.label(): String =
    when (this) {
        KeyValidity.DAYS30 -> pluralStringResource(R.plurals.garmin_key_valid_days, 30, 30)
        KeyValidity.DAYS90 -> pluralStringResource(R.plurals.garmin_key_valid_days, 90, 90)
        KeyValidity.DAYS180 -> pluralStringResource(R.plurals.garmin_key_valid_days, 180, 180)
        KeyValidity.YEAR -> stringResource(R.string.garmin_key_valid_year)
    }
