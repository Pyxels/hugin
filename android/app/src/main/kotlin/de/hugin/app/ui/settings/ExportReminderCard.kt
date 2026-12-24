package de.hugin.app.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.ExportReminder

/** Says on Today that an export is overdue. */
@Composable
fun ExportReminderCard(reminder: ExportReminder, onOpen: () -> Unit, onLater: () -> Unit) {
    HuginCard(
        onClick = onOpen,
        contentPadding =
            PaddingValues(
                start = Space.card,
                top = Space.card,
                end = Space.card,
                bottom = Space.tight,
            ),
    ) {
        Text(
            stringResource(R.string.export_reminder),
            style = MaterialTheme.typography.titleMedium,
        )
        Text(
            lastExportText(reminder.exported),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            TextButton(onLater, contentPadding = PaddingValues()) {
                Text(stringResource(R.string.export_reminder_later))
            }
            TextButton(onOpen, contentPadding = PaddingValues()) {
                // Flush with the edge, for the button is wider than a short word.
                Text(
                    stringResource(R.string.export_action),
                    Modifier.widthIn(min = ButtonDefaults.MinWidth),
                    textAlign = TextAlign.End,
                )
            }
        }
    }
}
