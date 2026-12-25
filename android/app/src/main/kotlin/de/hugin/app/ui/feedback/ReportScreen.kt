package de.hugin.app.ui.feedback

import android.graphics.Bitmap
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Feedback
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.theme.ReportPicture
import de.hugin.app.ui.theme.Space
import kotlinx.coroutines.launch

/** One report. Save is for its words; its marks are stored when they are done. */
@Composable
fun ReportScreen(feedback: Feedback, id: String, onBack: () -> Unit) {
    val report = feedback.reports?.find { it.id == id }
    val picture by
        produceState<Bitmap?>(null, id, report?.hasPicture) {
            if (report?.hasPicture == true) value = feedback.picture(id)
        }
    // Null until they are changed.
    var typed by rememberSaveable { mutableStateOf<String?>(null) }
    val words = typed ?: report?.words.orEmpty()
    val isChanged = report != null && words.trim() != report.words
    var isWriting by remember { mutableStateOf(false) }
    var hasFailed by remember { mutableStateOf(false) }
    var isMarking by rememberSaveable { mutableStateOf(false) }
    var isDeleting by rememberSaveable { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    fun write(call: suspend () -> Boolean, onDone: () -> Unit = {}) {
        if (isWriting) return
        isWriting = true
        scope.launch {
            hasFailed = !call()
            isWriting = false
            if (!hasFailed) onDone()
        }
    }
    val back = askingBack(isChanged && !isWriting, onBack)
    Scaffold { padding ->
        if (report == null) return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding)
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(report.time(), back, report.kindOnScreen())
            HuginCard {
                FeedbackWords(words) { typed = it }
                picture?.let {
                    MarkedPicture(
                        it,
                        report.marks,
                        stringResource(R.string.feedback_picture),
                        Modifier.align(Alignment.CenterHorizontally)
                            .padding(vertical = Space.gap)
                            .heightIn(max = ReportPicture.page),
                    )
                    MarkUpButton(report.marks.isNotEmpty()) {
                        hasFailed = false
                        isMarking = true
                    }
                }
                Caption(
                    stringResource(
                        R.string.feedback_facts,
                        report.app,
                        report.android,
                        report.device,
                        report.screenDp,
                        report.font * 100.0,
                    )
                )
            }
            if (hasFailed) ErrorText(stringResource(R.string.feedback_not_saved))
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                DeleteButton { isDeleting = true }
                MainButton(
                    stringResource(R.string.save),
                    { write({ feedback.update(report.copy(words = words.trim())) }, onBack) },
                    Modifier.weight(1f),
                    enabled = isChanged && !isWriting,
                )
            }
        }
    }
    val marked = picture
    if (isMarking && report != null && marked != null) {
        MarkUp(
            marked,
            report.marks,
            onDone = {
                write({ feedback.update(report.copy(marks = it)) }) { isMarking = false }
            },
            onClose = {
                hasFailed = false
                isMarking = false
            },
            hasFailed = hasFailed,
        )
    }
    if (isDeleting && report != null) {
        DeleteDialog(
            stringResource(R.string.feedback_delete_question),
            onDelete = { write({ feedback.delete(id) }, onBack) },
            onClose = { isDeleting = false },
        )
    }
}
