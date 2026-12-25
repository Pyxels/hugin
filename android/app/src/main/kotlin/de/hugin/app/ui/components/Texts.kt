package de.hugin.app.ui.components

import androidx.compose.foundation.ScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette

/** Why a form or sheet was not saved, or a request failed, below what it is about. */
@Composable
fun ErrorText(text: String, modifier: Modifier = Modifier, textAlign: TextAlign? = null) {
    Text(
        text,
        modifier,
        color = Palette.error,
        textAlign = textAlign,
        style = MaterialTheme.typography.bodyMedium,
    )
}

/**
 * Scrolls a form to its end for a new [problem], which would push the button there off the screen.
 */
@Composable
fun ScrollToProblem(problem: Any?, scroll: ScrollState) {
    LaunchedEffect(problem) {
        if (problem == null) return@LaunchedEffect
        // Once its text is laid out.
        withFrameNanos {}
        scroll.animateScrollTo(scroll.maxValue, Motion.change())
    }
}

/** What a card, a field or a list is about, above it. */
@Composable
fun Label(text: String) {
    Text(text, color = Palette.muted, style = MaterialTheme.typography.bodyMedium)
}

/** An explanation. */
@Composable
fun About(text: String) {
    Text(text, color = Palette.muted, style = MaterialTheme.typography.titleSmall)
}

/** A small remark on what is above it. */
@Composable
fun Caption(text: String, modifier: Modifier = Modifier, textAlign: TextAlign? = null) {
    Text(
        text,
        modifier,
        color = Palette.muted,
        textAlign = textAlign,
        style = MaterialTheme.typography.bodySmall,
    )
}

/** Stands for a list or a value that is empty. */
@Composable
fun NoneText(text: String) {
    Text(text, color = Palette.muted, style = MaterialTheme.typography.bodyLarge)
}

/** [text] with the first [strong] in it in bold and dark. */
@Composable
fun withStrong(text: String, strong: String): AnnotatedString = buildAnnotatedString {
    append(text)
    val start = text.indexOf(strong)
    if (start < 0) return@buildAnnotatedString
    addStyle(
        SpanStyle(Palette.text, fontWeight = FontWeight.ExtraBold),
        start,
        start + strong.length,
    )
}
