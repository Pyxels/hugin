package de.hugin.app.ui.components

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SheetState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.ui.theme.Palette
import kotlinx.coroutines.flow.first

/** Up to five digits and two decimals, while typing. */
val DecimalInput = Regex("""\d{0,5}(\.\d{0,2})?""")

/** A [text] to start from, selected, so that typing replaces it. */
fun selected(text: String) = TextFieldValue(text, TextRange(0, text.length))

/** The one number of a [sheet], large and with the keyboard open. Refuses what is not [allowed]. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BigNumberField(
    sheet: SheetState,
    input: TextFieldValue,
    allowed: Regex,
    suffix: String,
    isError: Boolean,
    onChange: (TextFieldValue) -> Unit,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(focus, sheet) {
        // The sheet listens for Back once it is visible. If the keyboard came first, Back would
        // close the sheet in its place.
        snapshotFlow { sheet.isVisible }.first { it }
        withFrameNanos {}
        focus.requestFocus()
    }
    OutlinedTextField(
        input,
        {
            val next = it.withPoint()
            if (allowed.matches(next.text)) onChange(next)
        },
        modifier.focusRequester(focus),
        textStyle = MaterialTheme.typography.displaySmall.copy(textAlign = TextAlign.Center),
        suffix = { Suffix(suffix) },
        isError = isError,
        singleLine = true,
        keyboardOptions =
            KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions { onDone() },
        shape = MaterialTheme.shapes.small,
    )
}

/** One of several numbers of a form. Selected when it gets the focus and by every tap. */
@Composable
fun DecimalField(
    text: String,
    label: String?,
    suffix: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    isError: Boolean = false,
    imeAction: ImeAction = ImeAction.Next,
) {
    var typed by remember { mutableStateOf(TextFieldValue(text)) }
    var focused by remember { mutableStateOf(false) }
    // Something else than typing can change the text too.
    val field =
        when {
            typed.text == text -> typed
            focused -> selected(text)
            else -> TextFieldValue(text)
        }
    val current by rememberUpdatedState(text)
    // After the tap that brought the focus has placed the cursor.
    LaunchedEffect(focused) { if (focused) typed = selected(text) }
    val interactions = remember { MutableInteractionSource() }
    LaunchedEffect(interactions) {
        interactions.interactions.collect {
            if (it is PressInteraction.Release) typed = selected(current)
        }
    }
    OutlinedTextField(
        field,
        {
            val next = it.withPoint()
            if (DecimalInput.matches(next.text)) {
                // [text] can be a key press behind, and one that is undone counts too.
                val isChanged = next.text != text || next.text != typed.text
                typed = next
                if (isChanged) onChange(next.text)
            }
        },
        modifier.onFocusChanged { focused = it.isFocused },
        label = label?.let { { Text(it) } },
        suffix = { Suffix(suffix) },
        isError = isError,
        singleLine = true,
        keyboardOptions =
            KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = imeAction),
        interactionSource = interactions,
        shape = MaterialTheme.shapes.small,
    )
}

private fun TextFieldValue.withPoint() = copy(text = text.replace(',', '.'))

@Composable
private fun Suffix(text: String) {
    Text(text, color = Palette.muted, style = MaterialTheme.typography.bodyLarge)
}
