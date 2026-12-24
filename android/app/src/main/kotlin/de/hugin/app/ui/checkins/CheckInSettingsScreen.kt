package de.hugin.app.ui.checkins

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDefaults
import androidx.compose.material3.TimePickerDialog
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.lifecycle.compose.LifecycleResumeEffect
import de.hugin.app.CheckInReminders
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.rememberPermissionRequest
import de.hugin.app.ui.settings.GroupRow
import de.hugin.app.ui.settings.GroupScreen
import de.hugin.app.ui.short
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.CheckInTagSetting
import de.hugin.bridge.Hugin
import de.hugin.bridge.ReminderSetting
import de.hugin.bridge.ReminderSettings
import java.time.LocalTime
import kotlinx.coroutines.launch

private val MinutesAfterAlarm = listOf(15, 30, 60)

/** The reminders, the tags and the way to the past check-ins. */
@Composable
fun CheckInSettingsScreen(
    core: Core,
    reminders: CheckInReminders,
    onBack: () -> Unit,
    onOpenPast: () -> Unit,
) {
    val settings = core.query { it.reminderSettings() }?.value
    val tags = core.query { it.checkInTags() }?.value
    var edited by rememberSaveable { mutableStateOf<String?>(null) }
    GroupScreen(
        stringResource(R.string.check_ins),
        onBack,
        isLoaded = settings != null && tags != null,
    ) {
        GroupRow(
            stringResource(R.string.check_in_past),
            stringResource(R.string.check_in_past_about),
            onOpenPast,
        )
        settings?.let { settings ->
            Reminders(reminders, settings) { core.send { hugin -> hugin.setReminder(it) } }
        }
        HuginCard {
            About(stringResource(R.string.tags_about))
            tags?.forEach { tag ->
                fun show(isShown: Boolean) = core.send { it.hideCheckInTag(tag.id, !isShown) }
                if (tag.isOwn) OwnTagRow(tag, onEdit = { edited = tag.id }, onChange = ::show)
                else SwitchRow(tag.name, about = null, isOn = !tag.hidden, onChange = ::show)
            }
        }
    }
    tags
        ?.find { it.id == edited }
        ?.let { key(it.id) { TagDialog(core, it, onClose = { edited = null }) } }
}

/** The name opens the tag, only the switch hides it. */
@Composable
private fun OwnTagRow(tag: CheckInTagSetting, onEdit: () -> Unit, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier.weight(1f)
                .heightIn(min = Space.touchTarget)
                .clickable(
                    onClickLabel = stringResource(R.string.tag_edit),
                    role = Role.Button,
                    onClick = onEdit,
                ),
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                tag.name,
                Modifier.weight(1f, fill = false),
                style = MaterialTheme.typography.bodyLarge,
            )
            Icon(
                painterResource(R.drawable.ic_pencil),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.muted,
            )
        }
        Switch(
            !tag.hidden,
            onChange,
            Modifier.semantics { contentDescription = tag.name },
        )
    }
}

/** Renames one of the user's own tags or deletes it. */
@Composable
private fun TagDialog(core: Core, tag: CheckInTagSetting, onClose: () -> Unit) {
    var name by rememberSaveable { mutableStateOf(tag.name) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var isWriting by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    fun write(call: (Hugin) -> Unit) {
        if (isWriting) return
        isWriting = true
        scope.launch {
            try {
                core.write(call)
                onClose()
            } catch (e: BridgeException) {
                error = e
                isWriting = false
            }
        }
    }
    fun save() {
        if (name.isNotBlank()) write { it.renameCheckInTag(tag.id, name) }
    }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(tag.name, style = MaterialTheme.typography.titleLarge) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                OutlinedTextField(
                    name,
                    {
                        name = it
                        error = null
                    },
                    Modifier.fillMaxWidth(),
                    label = { Text(stringResource(R.string.tag_name)) },
                    singleLine = true,
                    keyboardOptions =
                        KeyboardOptions(
                            capitalization = KeyboardCapitalization.Sentences,
                            imeAction = ImeAction.Done,
                        ),
                    keyboardActions = KeyboardActions { save() },
                    shape = MaterialTheme.shapes.small,
                )
                error?.let { ErrorText(it.text()) }
                    ?: About(stringResource(R.string.tag_rename_about))
            }
        },
        confirmButton = {
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                DeleteButton { deleting = true }
                Button(
                    ::save,
                    Modifier.weight(1f).heightIn(min = Space.touchTarget),
                    enabled = name.isNotBlank(),
                ) {
                    Text(stringResource(R.string.save))
                }
            }
        },
    )
    if (deleting) {
        DeleteDialog(
            stringResource(R.string.tag_delete_question, tag.name),
            onDelete = { write { it.deleteCheckInTag(tag.id) } },
            onClose = { deleting = false },
        )
    }
}

@Composable
private fun Reminders(
    reminders: CheckInReminders,
    settings: ReminderSettings,
    onChange: (ReminderSetting) -> Unit,
) {
    var canRemind by remember { mutableStateOf(reminders.canRemind()) }
    LifecycleResumeEffect(reminders) {
        canRemind = reminders.canRemind()
        onPauseOrDispose {}
    }
    val askPermission = rememberPermissionRequest(onResult = { canRemind = reminders.canRemind() })
    if (!canRemind && (settings.isMorningOn || settings.isEveningOn)) {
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
                settings.isMorningOn,
                onChange = {
                    onChange(ReminderSetting.MorningOn(it))
                    if (it) askPermission()
                },
            )
            Appearing(settings.isMorningOn, above = Space.tight) {
                About(stringResource(R.string.reminder_after))
                PillPicker(
                    MinutesAfterAlarm,
                    settings.minutes.toInt(),
                    { stringResource(R.string.duration_minutes, it) },
                ) {
                    onChange(ReminderSetting.Minutes(it.toUInt()))
                }
                TimeRow(stringResource(R.string.reminder_fixed), settings.morningTime) {
                    onChange(ReminderSetting.MorningTime(it))
                }
                About(stringResource(R.string.reminder_alarm_about))
            }
        }
    }
    HuginCard {
        Column {
            SwitchRow(
                stringResource(R.string.reminder_evening),
                stringResource(R.string.reminder_evening_about),
                settings.isEveningOn,
                onChange = {
                    onChange(ReminderSetting.EveningOn(it))
                    if (it) askPermission()
                },
            )
            Appearing(settings.isEveningOn, above = Space.tight) {
                TimeRow(stringResource(R.string.reminder_time), settings.eveningTime) {
                    onChange(ReminderSetting.EveningTime(it))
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
