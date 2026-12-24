package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.asInput
import de.hugin.app.ui.components.DecimalField
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Food
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.Hugin
import kotlinx.coroutines.launch

/** Adds a portion to [food], or changes the size of [portion] or deletes it. */
@Composable
fun PortionDialog(
    core: Core,
    food: Food,
    portion: FoodPortion?,
    onSaved: (FoodPortion) -> Unit,
    onDeleted: () -> Unit,
    onClose: () -> Unit,
) {
    var name by remember { mutableStateOf(portion?.name.orEmpty()) }
    var size by remember { mutableStateOf(portion?.size?.asInput().orEmpty()) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    var deleting by remember { mutableStateOf(false) }
    var writing by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    fun <T> write(call: (Hugin) -> T, onWritten: (T) -> Unit) {
        if (writing) return
        writing = true
        scope.launch {
            try {
                onWritten(core.write(call))
                onClose()
            } catch (e: BridgeException) {
                error = e
                writing = false
            }
        }
    }

    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() }
    AlertDialog(
        onDismissRequest = onClose,
        title = {
            Text(
                portion?.name ?: stringResource(R.string.food_portion_new),
                style = MaterialTheme.typography.titleLarge,
            )
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                if (portion == null) {
                    OutlinedTextField(
                        name,
                        {
                            name = it
                            error = null
                        },
                        Modifier.fillMaxWidth().focusRequester(focus),
                        label = { Text(stringResource(R.string.food_portion_name)) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                        shape = MaterialTheme.shapes.small,
                    )
                }
                DecimalField(
                    size,
                    // A unit inside the field only shows once it has the focus or a number.
                    stringResource(R.string.food_portion_size, food.base.unitText(null)),
                    suffix = "",
                    onChange = {
                        size = it
                        error = null
                    },
                    if (portion == null) Modifier.fillMaxWidth()
                    else Modifier.fillMaxWidth().focusRequester(focus),
                    imeAction = ImeAction.Done,
                )
                error?.let {
                    ErrorText(it.text())
                }
            }
        },
        confirmButton = {
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                if (portion != null) DeleteButton { deleting = true }
                else {
                    OutlinedButton(
                        onClose,
                        Modifier.weight(1f).heightIn(min = Space.touchTarget),
                    ) {
                        Text(stringResource(R.string.cancel))
                    }
                }
                // The field shows a rounded size
                val next =
                    if (portion != null && size == portion.size.asInput()) portion
                    else size.toDoubleOrNull()?.let { FoodPortion(name, it) }
                Button(
                    { if (next != null) write({ it.savePortion(food.id, next) }, onSaved) },
                    Modifier.weight(1f).heightIn(min = Space.touchTarget),
                    enabled = next != null,
                ) {
                    Text(stringResource(R.string.save))
                }
            }
        },
    )
    if (deleting && portion != null) {
        DeleteDialog(
            stringResource(R.string.food_portion_delete_question, portion.name),
            onDelete = { write({ it.deletePortion(food.id, portion.name) }) { onDeleted() } },
            onClose = { deleting = false },
        )
    }
}
