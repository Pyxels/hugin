package de.hugin.app.ui.settings

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Backup
import de.hugin.app.BackupState
import de.hugin.app.BackupStep
import de.hugin.app.Core
import de.hugin.app.ExportInterrupted
import de.hugin.app.PlanImport
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.short
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BackupStatus
import de.hugin.bridge.BridgeException
import de.hugin.bridge.ImportUndo
import java.time.LocalDate

/** For any provider to keep the name as it is: the file is not of a type Android knows. */
private const val BINARY = "application/octet-stream"

@Composable
fun YourDataScreen(
    core: Core,
    backup: Backup,
    planImport: PlanImport,
    today: LocalDate,
    onBack: () -> Unit,
) {
    val status = core.query(today) { it.backupStatus(today) }?.value
    GroupScreen(stringResource(R.string.your_data), onBack, isLoaded = status != null) {
        status?.let {
            YourData(backup, it, today)
            PlanImportCard(planImport)
        }
    }
}

/** Export, import and undoing the last import. */
@Composable
private fun YourData(backup: Backup, status: BackupStatus, today: LocalDate) {
    val state by backup.state.collectAsStateWithLifecycle()
    // Not saved: the typed password is not either, and without it the export would have none.
    var exporting by remember { mutableStateOf(false) }
    val savePicker =
        rememberLauncherForActivityResult(CreateDocument(BINARY)) { backup.export(it, today) }
    val openPicker = rememberLauncherForActivityResult(OpenDocument()) { it?.let(backup::open) }
    val busy = state is BackupState.Working

    HuginCard {
        Text(lastExportText(status.exported), style = MaterialTheme.typography.titleMedium)
        Text(
            stringResource(R.string.your_data_about),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
        Outcome(state)
        Row(
            Modifier.padding(top = Space.gap),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            OutlinedButton(
                { openPicker.launch(arrayOf("*/*")) },
                Modifier.weight(1f).heightIn(min = Space.touchTarget),
                enabled = !busy,
            ) {
                Text(stringResource(R.string.import_action))
            }
            Button(
                { exporting = true },
                Modifier.weight(1f).heightIn(min = Space.touchTarget),
                enabled = !busy,
            ) {
                Text(stringResource(R.string.export_action))
            }
        }
    }
    status.undo?.let { UndoCard(it, enabled = !busy, onUndo = { backup.undo(today) }) }

    if (exporting) {
        ExportSheet(
            onExport = { password ->
                exporting = false
                backup.prepareExport(password)
                savePicker.launch(exportName(today, encrypted = password.isNotEmpty()))
            },
            onClose = { exporting = false },
        )
    }
    when (val current = state) {
        is BackupState.PasswordNeeded ->
            PasswordSheet(current, onOpen = backup::unlock, onClose = backup::cancel)
        is BackupState.Checked ->
            ImportSheet(
                current.preview,
                onReplace = { backup.import(today) },
                onClose = backup::cancel,
            )
        else -> {}
    }
}

private fun exportName(today: LocalDate, encrypted: Boolean) =
    if (encrypted) "hugin-$today.db.age" else "hugin-$today.db"

@Composable
fun lastExportText(day: LocalDate?): String =
    if (day == null) stringResource(R.string.export_never)
    else stringResource(R.string.export_last, day.short())

/** What the export or import does now, or how it ended. */
@Composable
private fun Outcome(state: BackupState) {
    val text =
        when (state) {
            is BackupState.Working -> stringResource(state.step.working)
            is BackupState.Done -> stringResource(state.step.done ?: return)
            is BackupState.Failed ->
                if (state.fileLost)
                    "${state.backupText()} ${stringResource(R.string.export_file_lost)}"
                else state.backupText()
            else -> return
        }
    Text(
        text,
        Modifier.padding(top = Space.tight).semantics { liveRegion = LiveRegionMode.Polite },
        color = if (state is BackupState.Failed) Palette.error else Palette.text,
        style = MaterialTheme.typography.bodyLarge,
    )
    if (state is BackupState.Working) LinearProgressIndicator(Modifier.fillMaxWidth())
}

private val BackupStep.working
    get() =
        when (this) {
            BackupStep.Export -> R.string.export_working
            BackupStep.Check -> R.string.import_checking
            BackupStep.Import -> R.string.import_working
            BackupStep.Undo -> R.string.import_undoing
        }

/** Null for the check, which ends in a sheet. */
private val BackupStep.done
    get() =
        when (this) {
            BackupStep.Export -> R.string.export_done
            BackupStep.Check -> null
            BackupStep.Import -> R.string.import_done
            BackupStep.Undo -> R.string.import_undone
        }

@Composable
private fun BackupState.Failed.backupText(): String {
    val exporting = step == BackupStep.Export
    return when {
        error is ExportInterrupted -> stringResource(R.string.export_interrupted)
        error is BridgeException.NoSpace && exporting -> stringResource(R.string.export_no_space)
        error is BridgeException -> error.text()
        exporting -> stringResource(R.string.export_place_not_reached)
        else -> stringResource(R.string.import_file_not_reached)
    }
}

@Composable
private fun UndoCard(undo: ImportUndo, enabled: Boolean, onUndo: () -> Unit) {
    var asking by rememberSaveable { mutableStateOf(false) }
    HuginCard {
        Text(
            stringResource(R.string.import_last, undo.imported.short()),
            style = MaterialTheme.typography.titleMedium,
        )
        Text(
            stringResource(R.string.import_undo_until, undo.until.short()),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
        OutlinedButton(
            { asking = true },
            Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = enabled,
        ) {
            Text(stringResource(R.string.import_undo))
        }
    }
    if (asking) {
        AlertDialog(
            onDismissRequest = { asking = false },
            confirmButton = {
                TextButton({
                    asking = false
                    onUndo()
                }) {
                    Text(stringResource(R.string.import_undo))
                }
            },
            dismissButton = {
                TextButton({ asking = false }) { Text(stringResource(R.string.cancel)) }
            },
            text = {
                Text(
                    stringResource(R.string.import_undo_question, undo.imported.short()),
                    style = MaterialTheme.typography.bodyLarge,
                )
            },
        )
    }
}
