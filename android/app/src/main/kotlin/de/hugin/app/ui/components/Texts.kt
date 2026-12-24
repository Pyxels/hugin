package de.hugin.app.ui.components

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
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
fun Caption(text: String, modifier: Modifier = Modifier) {
    Text(text, modifier, color = Palette.muted, style = MaterialTheme.typography.bodySmall)
}

/** Stands for a list or a value that is empty. */
@Composable
fun NoneText(text: String) {
    Text(text, color = Palette.muted, style = MaterialTheme.typography.bodyLarge)
}
