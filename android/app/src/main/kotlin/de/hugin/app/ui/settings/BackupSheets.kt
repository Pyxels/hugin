package de.hugin.app.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.editableText
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.BackupState
import de.hugin.app.R
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.Content
import de.hugin.bridge.ImportPreview

/** Asks for the password of an export, empty for none. Never puts it into the saved state. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExportSheet(onExport: (password: String) -> Unit, onClose: () -> Unit) {
    val password = remember { TextFieldState() }
    val repeated = remember { TextFieldState() }
    var refused by remember { mutableStateOf<Pair<String, String>?>(null) }
    val typed = password.text.toString() to repeated.text.toString()
    val differ = typed == refused

    fun export() {
        if (typed.first == typed.second) onExport(typed.first) else refused = typed
    }
    HuginSheet(onClose) {
        Title(stringResource(R.string.export_title))
        About(stringResource(R.string.export_about))
        PasswordField(password, stringResource(R.string.export_password), differ, ImeAction.Next)
        PasswordField(
            repeated,
            stringResource(R.string.export_password_repeat),
            differ,
            ImeAction.Done,
            onKey = { export() },
        )
        if (differ) ErrorText(stringResource(R.string.export_passwords_differ))
        About(stringResource(R.string.export_password_about))
        Button(
            ::export,
            Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(stringResource(R.string.export_choose_place))
        }
    }
}

/** Asks for the password of the picked file. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PasswordSheet(
    state: BackupState.PasswordNeeded,
    onOpen: (password: String) -> Unit,
    onClose: () -> Unit,
) {
    val password = remember { TextFieldState() }
    var tried by remember { mutableStateOf("") }
    val typed = password.text.toString()
    val wrong = state.wrong && typed == tried
    val canOpen = typed.isNotEmpty() && !state.checking

    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() }

    fun open() {
        if (!canOpen) return
        tried = typed
        onOpen(typed)
    }
    HuginSheet(onClose) {
        Title(stringResource(R.string.import_password_title))
        PasswordField(
            password,
            stringResource(R.string.import_password),
            wrong,
            ImeAction.Done,
            Modifier.focusRequester(focus),
            onKey = { open() },
        )
        if (wrong) ErrorText(stringResource(R.string.import_wrong_password))
        Button(
            ::open,
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = canOpen,
        ) {
            Text(
                stringResource(
                    if (state.checking) R.string.import_checking else R.string.import_open
                )
            )
        }
    }
}

/** Shows what a file holds beside what it would replace. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ImportSheet(preview: ImportPreview, onReplace: () -> Unit, onClose: () -> Unit) {
    HuginSheet(onClose) {
        Title(stringResource(R.string.import_title))
        About(stringResource(R.string.import_exported_on, preview.exported.short()))
        PreviewRow(
            label = "",
            stringResource(R.string.import_in_file),
            stringResource(R.string.import_in_app),
            MaterialTheme.typography.bodyMedium,
        )
        preview.rows.forEach {
            PreviewRow(
                it.content.label(),
                stringResource(R.string.import_count, it.inFile.toInt()),
                stringResource(R.string.import_count, it.inApp.toInt()),
                MaterialTheme.typography.titleMedium,
            )
        }
        About(stringResource(R.string.import_about))
        Row(
            Modifier.padding(top = Space.gap),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            OutlinedButton(onClose, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.cancel))
            }
            Button(onReplace, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.import_replace))
            }
        }
    }
}

@Composable
private fun Content.label(): String =
    stringResource(
        when (this) {
            Content.WEIGHT_DAYS -> R.string.content_weight_days
            Content.FOOD_ENTRIES -> R.string.content_food_entries
            Content.HABITS -> R.string.habits
            Content.CHECK_IN_DAYS -> R.string.content_check_in_days
            Content.GARMIN_DAYS -> R.string.content_garmin_days
        }
    )

@Composable
private fun PreviewRow(label: String, inFile: String, inApp: String, style: TextStyle) {
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        Text(inFile, Modifier.weight(1f), textAlign = TextAlign.End, style = style)
        Text(
            inApp,
            Modifier.weight(1f),
            color = Palette.muted,
            textAlign = TextAlign.End,
            style = style,
        )
    }
}

/**
 * [onKey] replaces what the key of the keyboard does by itself. Compose shows accessibility
 * services the typed text, so they get bullets instead, like from Android's own password field.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PasswordField(
    password: TextFieldState,
    label: String,
    isError: Boolean,
    imeAction: ImeAction,
    modifier: Modifier = Modifier,
    onKey: KeyboardActionHandler? = null,
) {
    OutlinedSecureTextField(
        password,
        modifier.fillMaxWidth().semantics {
            editableText = AnnotatedString("\u2022".repeat(password.text.length))
        },
        label = { Text(label) },
        isError = isError,
        keyboardOptions =
            KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = imeAction),
        onKeyboardAction = onKey,
        shape = MaterialTheme.shapes.small,
    )
}

@Composable
internal fun Title(text: String) {
    Text(text, style = MaterialTheme.typography.titleLarge)
}

@Composable
internal fun About(text: String) {
    Text(text, color = Palette.muted, style = MaterialTheme.typography.titleSmall)
}

@Composable
internal fun ErrorText(text: String) {
    Text(
        text,
        color = MaterialTheme.colorScheme.error,
        style = MaterialTheme.typography.bodySmall,
    )
}
