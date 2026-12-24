package de.hugin.app.ui.checkins

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDefaults
import androidx.compose.material3.TimePickerDialog
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.CheckInReminders
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ReminderState
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.rememberPermissionRequest
import de.hugin.app.ui.settings.GroupRow
import de.hugin.app.ui.settings.GroupScreen
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import java.time.LocalTime

private val MinutesAfterAlarm = listOf(15, 30, 60)

/** The reminders, the tags and the way to the past check-ins. */
@Composable
fun CheckInSettingsScreen(
    core: Core,
    reminders: CheckInReminders,
    onBack: () -> Unit,
    onOpenPast: () -> Unit,
) {
    val state by reminders.state.collectAsStateWithLifecycle()
    val tags = core.query { it.checkInTags() }?.value
    GroupScreen(
        stringResource(R.string.check_ins),
        onBack,
        isLoaded = state != null && tags != null,
    ) {
        GroupRow(
            stringResource(R.string.check_in_past),
            stringResource(R.string.check_in_past_about),
            onOpenPast,
        )
        state?.let { Reminders(reminders, it) }
        HuginCard {
            About(stringResource(R.string.tags_about))
            tags?.forEach { tag ->
                SwitchRow(
                    tag.name,
                    about = null,
                    isOn = !tag.hidden,
                    onChange = { isShown -> core.send { it.hideCheckInTag(tag.id, !isShown) } },
                )
            }
        }
    }
}

@Composable
private fun Reminders(reminders: CheckInReminders, state: ReminderState) {
    var canRemind by remember { mutableStateOf(reminders.canRemind()) }
    LifecycleResumeEffect(reminders) {
        canRemind = reminders.canRemind()
        onPauseOrDispose {}
    }
    val askPermission = rememberPermissionRequest(onResult = { canRemind = reminders.canRemind() })
    if (!canRemind && (state.isMorningOn || state.isEveningOn)) {
        HuginCard {
            Text(
                stringResource(R.string.reminder_no_permission),
                color = Palette.error,
                style = MaterialTheme.typography.bodyLarge,
            )
        }
    }
    HuginCard {
        Column {
            SwitchRow(
                stringResource(R.string.reminder_morning),
                stringResource(R.string.reminder_morning_about),
                state.isMorningOn,
                onChange = {
                    reminders.set(state.copy(isMorningOn = it))
                    if (it) askPermission()
                },
            )
            Appearing(state.isMorningOn, above = Space.tight) {
                About(stringResource(R.string.reminder_after))
                PillPicker(
                    MinutesAfterAlarm,
                    state.minutes,
                    { stringResource(R.string.duration_minutes, it) },
                ) {
                    reminders.set(state.copy(minutes = it))
                }
                TimeRow(stringResource(R.string.reminder_fixed), state.morningTime) {
                    reminders.set(state.copy(morningTime = it))
                }
            }
        }
        About(stringResource(R.string.reminder_alarm_about))
    }
    HuginCard {
        Column {
            SwitchRow(
                stringResource(R.string.reminder_evening),
                stringResource(R.string.reminder_evening_about),
                state.isEveningOn,
                onChange = {
                    reminders.set(state.copy(isEveningOn = it))
                    if (it) askPermission()
                },
            )
            Appearing(state.isEveningOn, above = Space.tight) {
                TimeRow(stringResource(R.string.reminder_time), state.eveningTime) {
                    reminders.set(state.copy(eveningTime = it))
                }
            }
        }
    }
}

/** A time of day that a tap changes. */
@Composable
private fun TimeRow(text: String, time: LocalTime, onPick: (LocalTime) -> Unit) {
    var picking by rememberSaveable { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().heightIn(min = Space.touchTarget).clickable(role = Role.Button) {
            picking = true
        },
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        Text(
            time.short(),
            color = Palette.accent,
            style = MaterialTheme.typography.titleLarge,
        )
    }
    if (picking) TimeDialog(text, time, onPick, onClose = { picking = false })
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TimeDialog(
    title: String,
    time: LocalTime,
    onPick: (LocalTime) -> Unit,
    onClose: () -> Unit,
) {
    val state = rememberTimePickerState(time.hour, time.minute, is24Hour = true)
    TimePickerDialog(
        onDismissRequest = onClose,
        title = {
            Text(
                title,
                Modifier.padding(bottom = Space.card),
                style = MaterialTheme.typography.titleMedium,
            )
        },
        confirmButton = {
            TextButton({
                onPick(LocalTime.of(state.hour, state.minute))
                onClose()
            }) {
                Text(stringResource(R.string.ok))
            }
        },
        dismissButton = { TextButton(onClose) { Text(stringResource(R.string.cancel)) } },
    ) {
        TimePicker(
            state,
            colors = TimePickerDefaults.colors(clockDialColor = Palette.ground),
        )
    }
}
