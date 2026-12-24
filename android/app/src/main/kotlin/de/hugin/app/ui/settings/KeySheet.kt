package de.hugin.app.ui.settings

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.NewKey
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/** Where the user creates a key: the page of the keys, and what to tap to open it and on it. */
internal enum class KeySite(
    val url: String,
    @param:StringRes val open: Int,
    @param:StringRes val signIn: Int,
    @param:StringRes val create: Int,
) {
    Garmin(
        "https://connect.garmin.com/app/settings/personalApiToken",
        R.string.garmin_site_open,
        R.string.garmin_site_sign_in,
        R.string.garmin_site_create,
    ),
    Claude(
        "https://platform.claude.com/keys/api-keys",
        R.string.claude_site_open,
        R.string.claude_site_sign_in,
        R.string.claude_site_create,
    ),
}

/** The way to a key in three steps. With [onPaste] the last one is a button. */
@Composable
internal fun KeySteps(site: KeySite, onPaste: (() -> Unit)?) {
    val browser = LocalUriHandler.current
    val button = Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)
    Step(1) {
        OutlinedButton(
            {
                try {
                    browser.openUri(site.url)
                } catch (_: IllegalArgumentException) {
                    // There is no browser.
                }
            },
            button,
        ) {
            Text(stringResource(site.open), textAlign = TextAlign.Center)
        }
        StepText(stringResource(site.signIn))
    }
    Step(2) { StepText(stringResource(site.create)) }
    Step(3) {
        StepText(stringResource(R.string.key_copy))
        if (onPaste != null) {
            Button(onPaste, button) { Text(stringResource(R.string.key_paste)) }
        }
    }
}

@Composable
private fun Step(number: Int, content: @Composable ColumnScope.() -> Unit) {
    Row(
        Modifier.padding(top = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        Text(
            stringResource(R.string.key_step, number.toString()),
            color = Palette.accent,
            style = MaterialTheme.typography.titleMedium,
        )
        Column(verticalArrangement = Arrangement.spacedBy(Space.tight), content = content)
    }
}

@Composable
private fun StepText(text: String) {
    Text(text, style = MaterialTheme.typography.bodyLarge)
}

/** What is done once a year: another key, or none. [content] says more about the one there is. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun KeyOptionsSheet(
    @StringRes removeQuestion: Int,
    onNew: () -> Unit,
    onRemove: () -> Unit,
    onClose: () -> Unit,
    content: @Composable ColumnScope.() -> Unit = {},
) {
    var removing by rememberSaveable { mutableStateOf(false) }
    HuginSheet(onClose) {
        Title(stringResource(R.string.key))
        content()
        Row(
            Modifier.padding(top = Space.gap),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            DeleteButton(stringResource(R.string.key_remove)) { removing = true }
            OutlinedButton(onNew, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.key_new))
            }
        }
    }
    if (removing) {
        DeleteDialog(
            stringResource(removeQuestion),
            onDelete = {
                onClose()
                onRemove()
            },
            onClose = { removing = false },
            action = stringResource(R.string.key_remove),
        )
    }
}

/**
 * Asks for a key, which [onSave] has checked, [checking] meanwhile. What else is asked is [more],
 * and [missing] says what of it is still to be answered. With a [site] it first says how to get
 * another key. Never puts the key into the saved state.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun KeySheet(
    checking: String,
    state: NewKey?,
    site: KeySite?,
    onSave: (key: String) -> Unit,
    onClose: () -> Unit,
    missing: String? = null,
    more: @Composable ColumnScope.() -> Unit = {},
) {
    val key = remember { TextFieldState() }
    var tried by remember { mutableStateOf("") }
    val typed = key.text.toString()
    val isChecking = state == NewKey.Checking
    val canSave = typed.isNotBlank() && missing == null && !isChecking
    val refused = (state as? NewKey.Refused)?.takeIf { typed == tried }

    fun save() {
        if (!canSave) return
        tried = typed
        onSave(typed)
    }
    HuginSheet(onClose) {
        val title = stringResource(R.string.key)
        Title(title)
        site?.let { KeySteps(it, onPaste = null) }
        PasswordField(
            key,
            title,
            isError = refused != null,
            ImeAction.Done,
            onKey = { save() },
        )
        refused?.let { ErrorText(it.error?.text() ?: stringResource(R.string.key_not_stored)) }
        more()
        About(stringResource(R.string.key_about))
        Button(
            ::save,
            Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = canSave,
        ) {
            Text(if (isChecking) checking else stringResource(R.string.save))
        }
        missing?.let { Caption(it) }
    }
}
