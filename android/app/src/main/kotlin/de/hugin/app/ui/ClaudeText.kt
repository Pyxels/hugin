package de.hugin.app.ui

import androidx.annotation.StringRes
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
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

/**
 * Says what is sent, before the first photo, description or question to the coach. Without
 * [onContinue] it is only read.
 */
@Composable
fun ClaudeNote(
    onContinue: (() -> Unit)?,
    onClose: () -> Unit,
    @StringRes text: Int = R.string.claude_note,
) {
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
                stringResource(text),
                Modifier.verticalScroll(rememberScrollState()),
                style = MaterialTheme.typography.bodyLarge,
            )
        },
        confirmButton = {
            TextButton(onContinue ?: onClose) {
                Text(
                    stringResource(
                        if (onContinue == null) R.string.ok else R.string.claude_note_continue
                    )
                )
            }
        },
        dismissButton =
            onContinue?.let {
                { TextButton(onClose) { Text(stringResource(R.string.cancel)) } }
            },
    )
}

/**
 * Says what Claude does for food, or that the key cannot be read, and leads to its settings, where
 * a key is entered.
 */
@Composable
fun ClaudeSetUp(isKeyUnreadable: Boolean, onSetUp: () -> Unit, onClose: () -> Unit) {
    AlertDialog(
        onDismissRequest = onClose,
        title = {
            Text(
                stringResource(
                    if (isKeyUnreadable) R.string.key_line_unreadable
                    else R.string.claude_set_up_title
                ),
                style = MaterialTheme.typography.titleLarge,
            )
        },
        text = {
            Text(
                stringResource(
                    if (isKeyUnreadable) R.string.claude_key_unreadable
                    else R.string.claude_set_up_about
                ),
                Modifier.verticalScroll(rememberScrollState()),
                style = MaterialTheme.typography.bodyLarge,
            )
        },
        confirmButton = {
            TextButton(onSetUp) {
                Text(
                    stringResource(
                        if (isKeyUnreadable) R.string.coach_open_settings
                        else R.string.claude_set_up
                    )
                )
            }
        },
        dismissButton = { TextButton(onClose) { Text(stringResource(R.string.cancel)) } },
    )
}
