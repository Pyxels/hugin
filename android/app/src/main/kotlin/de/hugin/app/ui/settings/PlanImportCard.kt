package de.hugin.app.ui.settings

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.PlanImport
import de.hugin.app.PlanImportState
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanFilePreview

/** Replaces the training plan with one from a file. */
@Composable
fun PlanImportCard(planImport: PlanImport) {
    val state by planImport.state.collectAsStateWithLifecycle()
    val picker = rememberLauncherForActivityResult(OpenDocument()) { it?.let(planImport::open) }
    HuginCard {
        Text(stringResource(R.string.plan), style = MaterialTheme.typography.titleMedium)
        About(stringResource(R.string.plan_import_about))
        when (val current = state) {
            is PlanImportState.Done -> Outcome(stringResource(R.string.plan_import_done))
            is PlanImportState.Failed -> Outcome(current.reason(), isError = true)
            else -> {}
        }
        OutlinedButton(
            {
                planImport.clear()
                // Not every provider knows JSON files.
                picker.launch(arrayOf("*/*"))
            },
            Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = state != PlanImportState.Working,
        ) {
            Text(stringResource(R.string.plan_import))
        }
    }
    (state as? PlanImportState.Checked)?.let {
        PlanImportSheet(it.preview, onImport = planImport::import, onClose = planImport::clear)
    }
}

@Composable
private fun PlanImportState.Failed.reason(): String {
    val fault = error as? BridgeException ?: return stringResource(R.string.import_file_not_reached)
    return stringResource(R.string.plan_import_failed, fault.text())
}

@Composable
private fun Outcome(text: String, isError: Boolean = false) {
    Text(
        text,
        Modifier.padding(top = Space.tight).semantics { liveRegion = LiveRegionMode.Polite },
        color = if (isError) Palette.error else Palette.text,
        style = MaterialTheme.typography.bodyLarge,
    )
}

/** Shows what the file holds before it replaces the plan. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlanImportSheet(preview: PlanFilePreview, onImport: () -> Unit, onClose: () -> Unit) {
    HuginSheet(onClose) {
        Text(
            stringResource(R.string.plan_import_title),
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        Count(R.string.plan_weeks, preview.weeks)
        Count(R.string.plan_workouts, preview.workouts)
        Count(R.string.plan_dates, preview.dates)
        About(stringResource(R.string.plan_import_replaces))
        Row(
            Modifier.padding(top = Space.gap),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            OutlinedButton(onClose, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.cancel))
            }
            Button(onImport, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.import_action))
            }
        }
    }
}

@Composable
private fun Count(@StringRes label: Int, count: UInt) {
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            stringResource(label),
            Modifier.weight(1f),
            style = MaterialTheme.typography.bodyLarge,
        )
        Text(
            stringResource(R.string.import_count, count.toInt()),
            style = MaterialTheme.typography.titleMedium,
        )
    }
}
