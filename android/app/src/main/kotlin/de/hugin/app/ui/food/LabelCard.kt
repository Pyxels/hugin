package de.hugin.app.ui.food

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.ClaudeKey
import de.hugin.app.LabelReader
import de.hugin.app.R
import de.hugin.app.ui.ClaudeNote
import de.hugin.app.ui.claudeCost
import de.hugin.app.ui.claudeErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.costText
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodBase

/** How the label in the form came about, or how it did not. */
class LabelStatus(
    /** The last one that was read. */
    val label: ReadLabel?,
    /** Whether the label waits for [LabelCard]'s `onReplace`. */
    val isHeldBack: Boolean,
    /** Whether kcal and macros in the form contradict each other. */
    val isDoubtful: Boolean,
    /** Whether the app was closed with a photo that brought no label. */
    val isInterrupted: Boolean,
)

/**
 * Offers to photograph the label, and says what became of it. Without a key it offers to set up
 * Claude. The first use tells what is sent. [base] is that of the form, which [onReplace] gives up
 * for the label.
 */
@Composable
fun LabelCard(
    labels: LabelReader,
    status: LabelStatus,
    base: FoodBase,
    onPhotograph: () -> Unit,
    onCancel: () -> Unit,
    onReplace: () -> Unit,
) {
    val access by labels.claude.state.collectAsStateWithLifecycle()
    var isAsking by rememberSaveable { mutableStateOf(false) }
    val state = access ?: return
    val photograph = {
        when {
            state.key != ClaudeKey.STORED -> labels.claude.isSetUpOffered = true
            state.isNoteSeen -> onPhotograph()
            else -> isAsking = true
        }
    }
    val request = labels.request
    val label = status.label
    if (status.isInterrupted) {
        HuginCard { Line(stringResource(R.string.label_interrupted), isError = true) }
    }
    when {
        request != null ->
            HuginCard {
                Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                    if (request.error == null) Waiting(onCancel)
                    else Failed(request.error, labels::sendAgain, photograph)
                }
            }
        label != null ->
            HuginCard {
                Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                    if (status.isHeldBack) HeldBack(label.input.base, base, onReplace)
                    else Line(stringResource(R.string.label_read))
                    if (status.isDoubtful) Doubt()
                    Cost(label.cost)
                    PhotographButton(R.string.label_retake, photograph)
                }
            }
        else -> HuginCard { PhotographButton(R.string.label_photograph, photograph) }
    }
    if (isAsking) {
        ClaudeNote(
            onContinue = {
                isAsking = false
                labels.claude.noteSeen()
                onPhotograph()
            },
            onClose = { isAsking = false },
        )
    }
}

@Composable
fun Waiting(onCancel: () -> Unit, @StringRes text: Int = R.string.label_reading) {
    Line(stringResource(text))
    LinearProgressIndicator(Modifier.fillMaxWidth())
    TextButton(onCancel, Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)) {
        Text(stringResource(R.string.cancel))
    }
}

@Composable
private fun Failed(
    error: Exception,
    onSendAgain: () -> Unit,
    onPhotograph: () -> Unit,
) {
    Line(claudeErrorText(error), isError = true)
    if (error.claudeCost > 0) Cost(error.claudeCost)
    val modifier = Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)
    if (error is BridgeException.ClaudeNothingFound) {
        // The same photo gives the same answer.
        Button(onPhotograph, modifier) { PhotographText(R.string.label_retake) }
        OutlinedButton(onSendAgain, modifier) { Text(stringResource(R.string.label_send_again)) }
    } else {
        Button(onSendAgain, modifier) { Text(stringResource(R.string.label_send_again)) }
        PhotographButton(R.string.label_retake, onPhotograph)
    }
}

/** The label is for another [base] than what the user typed, [typed]. */
@Composable
private fun HeldBack(base: FoodBase, typed: FoodBase, onReplace: () -> Unit) {
    Line(
        stringResource(
            R.string.label_other_base,
            stringResource(base.label),
            stringResource(typed.label),
        )
    )
    Button(onReplace, Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)) {
        Text(stringResource(R.string.label_replace))
    }
}

@Composable
fun PhotographButton(@StringRes text: Int, onClick: () -> Unit) {
    OutlinedButton(onClick, Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)) {
        PhotographText(text)
    }
}

@Composable
private fun PhotographText(@StringRes text: Int) {
    Icon(painterResource(R.drawable.ic_camera), null, Modifier.size(IconSize.small))
    Spacer(Modifier.width(Space.tight))
    Text(stringResource(text))
}

@Composable
fun Line(text: String, isError: Boolean = false) {
    Text(
        text,
        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        color = if (isError) Palette.error else Palette.text,
        style = MaterialTheme.typography.bodyMedium,
    )
}

@Composable
fun Cost(dollars: Double, @StringRes text: Int = R.string.label_cost) {
    Text(
        stringResource(text, costText(dollars)),
        color = Palette.muted,
        style = MaterialTheme.typography.bodySmall,
    )
}
