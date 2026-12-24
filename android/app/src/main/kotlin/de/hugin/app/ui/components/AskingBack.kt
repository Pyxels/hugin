package de.hugin.app.ui.components

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import kotlinx.coroutines.launch

/**
 * A [HuginSheet] that asks before it closes while it [hasInput], and comes back when that is kept.
 * It cannot be closed while it [isBusy]. The question comes after the sheet, or it would lie behind
 * it once both are restored.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AskingSheet(
    hasInput: Boolean,
    onClose: () -> Unit,
    state: SheetState,
    footer: @Composable () -> Unit,
    isBusy: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    var isAsking by rememberSaveable { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    // A swipe calls what the sheet was given first.
    val asks by rememberUpdatedState(hasInput)
    val stays by rememberUpdatedState(isBusy)
    HuginSheet(
        {
            when {
                stays -> scope.launch { state.show() }
                asks -> isAsking = true
                else -> onClose()
            }
        },
        state,
        footer = footer,
        content = content,
    )
    if (isAsking) {
        DeleteDialog(
            stringResource(R.string.discard_question),
            onDelete = onClose,
            onClose = {
                isAsking = false
                scope.launch { state.show() }
            },
            action = stringResource(R.string.discard),
        )
    }
}

/**
 * [onBack] for the arrow of a form, which asks the [question] first while the form [hasInput]. The
 * key and the gesture ask too. It comes before what handles Back inside the form.
 */
@Composable
fun askingBack(
    hasInput: Boolean,
    onBack: () -> Unit,
    question: String = stringResource(R.string.discard_question),
): () -> Unit {
    var isAsking by rememberSaveable { mutableStateOf(false) }
    val back = { if (hasInput) isAsking = true else onBack() }
    BackHandler(hasInput, back)
    // What there was can be gone, also because Android ended the app.
    LaunchedEffect(hasInput) { if (!hasInput) isAsking = false }
    if (isAsking && hasInput) {
        DeleteDialog(
            question,
            onDelete = onBack,
            onClose = { isAsking = false },
            action = stringResource(R.string.discard),
        )
    }
    return back
}
