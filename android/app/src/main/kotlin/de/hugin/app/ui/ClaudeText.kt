package de.hugin.app.ui

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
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

/** What goes to Claude and when. All that Hugin ever sends is in here. */
@Composable
fun ClaudeSends() {
    Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
        Text(stringResource(R.string.claude_sends), style = MaterialTheme.typography.bodyLarge)
        Sent(R.drawable.ic_camera, R.string.claude_sends_food, R.string.claude_sends_food_about)
        Sent(R.drawable.ic_coach, R.string.claude_sends_coach, R.string.claude_sends_coach_about)
        Sent(R.drawable.ic_note, R.string.claude_sends_words, R.string.claude_sends_words_about)
        Sent(R.drawable.ic_sync, R.string.claude_sends_again, R.string.claude_sends_again_about)
        Sent(R.drawable.ic_lock, R.string.claude_sends_never, R.string.claude_sends_never_about)
        Sent(R.drawable.ic_timer, R.string.claude_keeps, R.string.claude_keeps_about)
    }
}

@Composable
private fun Sent(@DrawableRes icon: Int, @StringRes title: Int, @StringRes about: Int) {
    Row(
        Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = Palette.accent,
        )
        Column {
            Text(stringResource(title), style = MaterialTheme.typography.titleMedium)
            About(stringResource(about))
        }
    }
}

/**
 * Asks who has not agreed to it before to what goes to Claude, before it is sent. Without [onAgree]
 * it is only read.
 */
@Composable
fun ClaudeNote(onAgree: (() -> Unit)?, onClose: () -> Unit) {
    AlertDialog(
        onDismissRequest = onClose,
        title = {
            Text(
                stringResource(R.string.claude_note_title),
                style = MaterialTheme.typography.titleLarge,
            )
        },
        text = { Column(Modifier.verticalScroll(rememberScrollState())) { ClaudeSends() } },
        confirmButton = {
            TextButton(onAgree ?: onClose) {
                Text(stringResource(if (onAgree == null) R.string.ok else R.string.claude_agree))
            }
        },
        dismissButton =
            onAgree?.let {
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
