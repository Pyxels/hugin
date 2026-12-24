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
