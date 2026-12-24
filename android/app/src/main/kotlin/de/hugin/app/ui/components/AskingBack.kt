package de.hugin.app.ui.components

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import de.hugin.app.R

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
