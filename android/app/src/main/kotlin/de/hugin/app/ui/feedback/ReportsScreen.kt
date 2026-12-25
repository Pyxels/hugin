package de.hugin.app.ui.feedback

import android.graphics.Bitmap
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import de.hugin.app.Feedback
import de.hugin.app.R
import de.hugin.app.Report
import de.hugin.app.ZipState
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.dayAndTime
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.settings.GroupRow
import de.hugin.app.ui.settings.GroupScreen
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.ReportPicture
import de.hugin.app.ui.theme.Space
import java.time.LocalDate
import kotlinx.coroutines.launch

private const val ZIP = "application/zip"
private const val WORD_LINES = 2

/** Of the pixels of a picture, for a small one. */
private const val EVERY = 8

/** The group in the settings: the button on or off, and the way to the reports. */
@Composable
fun FeedbackScreen(feedback: Feedback, onBack: () -> Unit, onOpenReports: () -> Unit) {
    GroupScreen(stringResource(R.string.feedback), onBack, isLoaded = feedback.reports != null) {
        HuginCard {
            SwitchRow(
                stringResource(R.string.feedback_switch),
                stringResource(R.string.feedback_switch_about),
                feedback.isOn,
                feedback::turn,
            )
        }
        val count = feedback.reports.orEmpty().size + feedback.damaged
        GroupRow(
            stringResource(R.string.feedback_reports),
            if (count == 0) stringResource(R.string.feedback_none) else count.toString(),
            onOpenReports,
        )
    }
}

fun Report.time() = dayAndTime(at.toInstant().toEpochMilli())

/** Every report, to open, to save as one file or to delete. */
@Composable
fun ReportsScreen(
    feedback: Feedback,
    today: LocalDate,
    onBack: () -> Unit,
    onOpen: (id: String) -> Unit,
) {
    val reports = feedback.reports
    val damaged = feedback.damaged
    val resolver = LocalContext.current.contentResolver
    val picker =
        rememberLauncherForActivityResult(CreateDocument(ZIP)) { document ->
            document?.let { feedback.saveAll(resolver, it) }
        }
    val scope = rememberCoroutineScope()
    var isDeleting by rememberSaveable { mutableStateOf(false) }
    Scaffold { padding ->
        if (reports == null) return@Scaffold
        LazyColumn(
            Modifier.fillMaxSize().padding(padding),
            contentPadding = PaddingValues(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            item("header") { SubHeader(stringResource(R.string.feedback_reports), onBack) }
            item("all") {
                if (reports.isEmpty() && damaged == 0) {
                    HuginCard { NoneText(stringResource(R.string.feedback_none_about)) }
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                            val isIdle = feedback.zip != ZipState.Working
                            DeleteButton(stringResource(R.string.feedback_delete_all)) {
                                isDeleting = isIdle
                            }
                            MainButton(
                                stringResource(R.string.feedback_save_all),
                                { picker.launch("hugin-feedback-$today.zip") },
                                Modifier.weight(1f),
                                enabled = isIdle && reports.isNotEmpty(),
                            )
                        }
                        feedback.zip?.let { Outcome(it) }
                        if (damaged > 0) {
                            ErrorText(
                                pluralStringResource(R.plurals.feedback_damaged, damaged, damaged)
                            )
                        }
                    }
                }
            }
            items(reports, key = { it.id }) { ReportCard(feedback, it) { onOpen(it.id) } }
        }
    }
    if (isDeleting && reports != null) {
        val count = reports.size + damaged
        DeleteDialog(
            pluralStringResource(R.plurals.feedback_delete_all_question, count, count),
            onDelete = { scope.launch { feedback.deleteAll() } },
            onClose = { isDeleting = false },
        )
    }
}

@Composable
private fun Outcome(zip: ZipState) {
    Text(
        stringResource(
            when (zip) {
                ZipState.Working -> R.string.feedback_zip_working
                ZipState.Done -> R.string.feedback_zip_done
                ZipState.Failed -> R.string.feedback_zip_failed
            }
        ),
        Modifier.padding(horizontal = Space.tight).semantics {
            liveRegion = LiveRegionMode.Polite
        },
        color = if (zip == ZipState.Failed) Palette.error else Palette.text,
        style = MaterialTheme.typography.bodyLarge,
    )
}

@Composable
private fun ReportCard(feedback: Feedback, report: Report, onOpen: () -> Unit) {
    val picture by
        produceState<Bitmap?>(null, report.id) {
            if (report.hasPicture) value = feedback.picture(report.id, EVERY)
        }
    HuginCard(onClick = onOpen) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(ReportPicture.small), contentAlignment = Alignment.Center) {
                val shown = picture
                if (shown != null) MarkedPicture(shown, report.marks, description = null)
                else if (!report.hasPicture) {
                    Icon(
                        painterResource(R.drawable.ic_feedback),
                        contentDescription = null,
                        Modifier.size(IconSize.large),
                        tint = Palette.muted,
                    )
                }
            }
            Column(
                Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(Space.tight),
            ) {
                Text(report.time(), style = MaterialTheme.typography.titleMedium)
                Text(
                    report.kindOnScreen(),
                    color = Palette.muted,
                    style = MaterialTheme.typography.titleSmall,
                )
                if (report.words.isNotEmpty()) {
                    Text(
                        report.words,
                        maxLines = WORD_LINES,
                        overflow = TextOverflow.Ellipsis,
                        style = MaterialTheme.typography.titleSmall,
                    )
                }
            }
            Chevron()
        }
    }
}

/** Bug, on the screen Habit form */
@Composable
fun Report.kindOnScreen(): String =
    stringResource(R.string.feedback_kind_on_screen, stringResource(kind.label), screen)
