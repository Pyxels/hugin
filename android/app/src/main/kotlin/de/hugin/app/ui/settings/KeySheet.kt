package de.hugin.app.ui.settings

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import de.hugin.app.NewKey
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Space

/**
 * Asks for a key, which [onSave] has checked, [checking] meanwhile. What else is asked is [more].
 * Never puts the key into the saved state.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun KeySheet(
    title: String,
    about: String,
    checking: String,
    state: NewKey?,
    onSave: (key: String) -> Unit,
    onClose: () -> Unit,
    more: @Composable ColumnScope.() -> Unit = {},
) {
    val key = remember { TextFieldState() }
    var tried by remember { mutableStateOf("") }
    val typed = key.text.toString()
    val isChecking = state == NewKey.Checking
    val canSave = typed.isNotBlank() && !isChecking
    val refused = (state as? NewKey.Refused)?.takeIf { typed == tried }

    fun save() {
        if (!canSave) return
        tried = typed
        onSave(typed)
    }
    HuginSheet(onClose) {
        Title(title)
        About(about)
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
    }
}
