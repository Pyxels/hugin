package de.hugin.app.ui.feedback

import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.res.stringResource
import de.hugin.app.Feedback
import de.hugin.app.R
import de.hugin.app.ui.components.RoundButton

private val LocalFeedback = staticCompositionLocalOf<Feedback?> { null }

/** The [screens] with the feedback button in their headers, and its sheet over them. */
@Composable
fun FeedbackHost(feedback: Feedback, screens: @Composable () -> Unit) {
    CompositionLocalProvider(LocalFeedback provides feedback, screens)
    FeedbackSheet(feedback)
}

@Composable fun isFeedbackOn(): Boolean = LocalFeedback.current?.isOn == true

/** At the end of every header while it is turned on. */
@Composable
fun FeedbackButton() {
    val feedback = LocalFeedback.current?.takeIf { it.isOn } ?: return
    val window = LocalActivity.current?.window ?: return
    RoundButton(
        R.drawable.ic_feedback,
        stringResource(R.string.feedback),
        { feedback.open(window) },
    )
}
