package de.hugin.app.ui.components

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import de.hugin.app.R

/** Asks before anything is deleted. [question] names what goes, [action] what is done with it. */
@Composable
fun DeleteDialog(
    question: String,
    onDelete: () -> Unit,
    onClose: () -> Unit,
    action: String = stringResource(R.string.delete),
) {
    AlertDialog(
        onDismissRequest = onClose,
        confirmButton = {
            TextButton({
                onClose()
                onDelete()
            }) {
                Text(action)
            }
        },
        dismissButton = { TextButton(onClose) { Text(stringResource(R.string.cancel)) } },
        text = { Text(question, style = MaterialTheme.typography.bodyLarge) },
    )
}
