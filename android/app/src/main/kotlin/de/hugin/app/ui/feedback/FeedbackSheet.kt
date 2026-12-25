package de.hugin.app.ui.feedback

import androidx.activity.compose.BackHandler
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import de.hugin.app.Feedback
import de.hugin.app.R
import de.hugin.app.ReportKind
import de.hugin.app.ui.components.AskingSheet
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.Segments
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.components.asFooter
import de.hugin.app.ui.components.rememberHuginSheetState
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.ReportPicture

private const val WORD_LINES = 3

@get:StringRes
val ReportKind.label: Int
    get() =
        when (this) {
            ReportKind.Bug -> R.string.feedback_bug
            ReportKind.Idea -> R.string.feedback_idea
            ReportKind.Other -> R.string.feedback_other
        }

@Composable
fun FeedbackWords(words: String, onChange: (String) -> Unit) {
    OutlinedTextField(
        words,
        onChange,
        Modifier.fillMaxWidth(),
        label = { Text(stringResource(R.string.feedback_words)) },
        textStyle = MaterialTheme.typography.bodyLarge,
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
        minLines = WORD_LINES,
        shape = MaterialTheme.shapes.small,
    )
}

/** The report being written. Closing the sheet other than with its buttons only hides it. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FeedbackSheet(feedback: Feedback) {
    val report = feedback.draft?.takeIf { feedback.isSheetOpen } ?: return
    val picture = feedback.picture
    val state = rememberHuginSheetState()
    var isMarking by rememberSaveable { mutableStateOf(false) }
    // The sheet gets Back itself only once its window is up.
    BackHandler { feedback.hide() }
    LaunchedEffect(feedback.isDone) {
        if (!feedback.isDone) return@LaunchedEffect
        // A drag can interrupt the animation; the sheet closes all the same.
        try {
            state.hide()
        } finally {
            feedback.clear()
        }
    }
    // A sheet that was closing while it was saved comes back to say so.
    var isFailureShown by remember { mutableStateOf(false) }
    LaunchedEffect(feedback.hasFailed) {
        isFailureShown = false
        if (!feedback.hasFailed) return@LaunchedEffect
        try {
            state.show()
        } finally {
            isFailureShown = true
        }
    }
    AskingSheet(
        hasInput = false,
        feedback::hide,
        state,
        footer = {
            TwoButtons(
                stringResource(R.string.cancel),
                feedback::cancel,
                stringResource(R.string.save),
                feedback::save,
                Modifier.asFooter(),
                enabled = !feedback.isSaving && !feedback.isDone,
                canAccept = report.words.isNotBlank() || (report.hasPicture && picture != null),
            )
        },
        isBusy = feedback.isSaving || (feedback.hasFailed && !isFailureShown),
    ) {
        Text(
            stringResource(R.string.feedback),
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        Segments(
            ReportKind.entries,
            report.kind,
            label = { stringResource(it.label) },
            onPick = { feedback.draft = report.copy(kind = it) },
            ground = Palette.ground,
        )
        FeedbackWords(report.words) { feedback.draft = report.copy(words = it) }
        if (picture == null) ErrorText(stringResource(R.string.feedback_no_picture))
        else {
            SwitchRow(
                stringResource(R.string.feedback_include),
                about = null,
                isOn = report.hasPicture,
                onChange = { feedback.draft = report.copy(hasPicture = it) },
            )
        }
        if (picture != null && report.hasPicture) {
            MarkedPicture(
                picture,
                report.marks,
                stringResource(R.string.feedback_picture),
                Modifier.align(Alignment.CenterHorizontally).heightIn(max = ReportPicture.sheet),
            )
            MarkUpButton(report.marks.isNotEmpty()) { isMarking = true }
        }
        Caption(stringResource(R.string.feedback_keeps))
        if (feedback.hasFailed) ErrorText(stringResource(R.string.feedback_not_saved))
    }
    if (isMarking && picture != null) {
        MarkUp(
            picture,
            report.marks,
            onDone = {
                feedback.draft = report.copy(marks = it)
                isMarking = false
            },
            onClose = { isMarking = false },
        )
    }
}

@Composable
fun MarkUpButton(hasMarks: Boolean, onClick: () -> Unit) {
    val text = if (hasMarks) R.string.feedback_mark_change else R.string.feedback_mark
    LineButton(stringResource(text), onClick, Modifier.fillMaxWidth())
}
