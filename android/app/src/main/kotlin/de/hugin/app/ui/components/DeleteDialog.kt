package de.hugin.app.ui.components

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import de.hugin.app.R

/** Asks before anything is deleted. [question] names what goes. */
@Composable
fun DeleteDialog(question: String, onDelete: () -> Unit, onClose: () -> Unit) {
    AlertDialog(
        onDismissRequest = onClose,
        confirmButton = {
            TextButton({
                onClose()
                onDelete()
            }) {
                Text(stringResource(R.string.delete))
            }
        },
        dismissButton = { TextButton(onClose) { Text(stringResource(R.string.cancel)) } },
        text = { Text(question, style = MaterialTheme.typography.bodyLarge) },
    )
}
