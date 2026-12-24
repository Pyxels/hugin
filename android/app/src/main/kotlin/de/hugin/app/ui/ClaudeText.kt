package de.hugin.app.ui

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.bridge.BridgeException

/** What Claude cost, in dollars by its list prices. */
@Composable
fun costText(dollars: Double): String =
    when {
        dollars == 0.0 -> stringResource(R.string.claude_cost_none)
        dollars < 0.001 -> stringResource(R.string.claude_cost_least)
        dollars < 0.1 -> stringResource(R.string.claude_cost_small, dollars)
        else -> stringResource(R.string.claude_cost, dollars)
    }

/** What an answer cost that came to nothing. */
val Exception.claudeCost: Double
    get() =
        when (this) {
            is BridgeException.ClaudeUnusable -> cost
            is BridgeException.ClaudeNothingFound -> cost
            else -> 0.0
        }

/** Why there is no answer. Anything but a [BridgeException] means that the key is unreadable. */
@Composable
fun claudeErrorText(error: Exception): String =
    (error as? BridgeException)?.text() ?: stringResource(R.string.claude_key_unreadable)

/** Says what is sent, before the first photo or description. */
@Composable
fun ClaudeNote(onContinue: () -> Unit, onClose: () -> Unit) {
    AlertDialog(
        onDismissRequest = onClose,
        title = {
            Text(
                stringResource(R.string.claude_note_title),
                style = MaterialTheme.typography.titleLarge,
            )
        },
        text = {
            Text(
                stringResource(R.string.claude_note),
                style = MaterialTheme.typography.bodyLarge,
            )
        },
        confirmButton = {
            TextButton(onContinue) { Text(stringResource(R.string.claude_note_continue)) }
        },
        dismissButton = { TextButton(onClose) { Text(stringResource(R.string.cancel)) } },
    )
}
