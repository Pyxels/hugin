package de.hugin.app.ui.habits

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.components.StepButton
import de.hugin.app.ui.components.selected
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HabitNumber
import de.hugin.bridge.stepHabitNumber

private const val MAX_DIGITS = 6

/** An empty field counts as 0. */
fun String.number(): UInt = toUIntOrNull() ?: 0u

/**
 * A whole [number] to type or to step with the buttons beside it. Selected when tapped or stepped,
 * so that typing replaces it. A digit that would exceed [max] is refused.
 */
@Composable
fun NumberField(
    number: HabitNumber,
    text: String,
    suffix: String?,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    max: UInt? = null,
    isError: Boolean = false,
) {
    val value = text.number()
    var field by remember { mutableStateOf(TextFieldValue(text)) }
    fun step(up: Boolean) {
        val next = stepHabitNumber(number, value, up)?.toString() ?: return
        field = selected(next)
        onChange(next)
    }
    var focused by remember { mutableStateOf(false) }
    // After the tap that brought the focus has placed the cursor.
    LaunchedEffect(focused) { if (focused) field = selected(text) }
    Row(
        modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StepButton(
            R.drawable.ic_minus,
            stringResource(R.string.less),
            enabled = enabled && stepHabitNumber(number, value, false) != null,
            onStep = { step(false) },
        )
        OutlinedTextField(
            if (field.text == text) field else TextFieldValue(text, TextRange(text.length)),
            { next ->
                val fits = max == null || next.text.number() <= max
                if (fits && next.text.length <= MAX_DIGITS && next.text.all { it in '0'..'9' }) {
                    field = next
                    if (next.text != text) onChange(next.text)
                }
            },
            Modifier.weight(1f).onFocusChanged { focused = it.isFocused },
            enabled = enabled,
            textStyle = MaterialTheme.typography.headlineSmall.copy(textAlign = TextAlign.Center),
            placeholder = {
                Text(
                    "0",
                    Modifier.fillMaxWidth(),
                    color = Palette.muted,
                    textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.headlineSmall,
                )
            },
            suffix =
                suffix?.let {
                    {
                        Text(
                            it,
                            color = Palette.muted,
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                },
            isError = isError,
            singleLine = true,
            keyboardOptions =
                KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
            shape = MaterialTheme.shapes.small,
        )
        StepButton(
            R.drawable.ic_plus,
            stringResource(R.string.more),
            enabled = enabled && stepHabitNumber(number, value, true) != null,
            onStep = { step(true) },
        )
    }
}
