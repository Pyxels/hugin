package de.hugin.app.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/** Opens a [DeleteDialog]; sits to the left of the main action. */
@Composable
fun DeleteButton(text: String = stringResource(R.string.delete), onClick: () -> Unit) {
    OutlinedButton(
        onClick,
        Modifier.heightIn(min = Space.touchTarget),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = Palette.error),
        border = BorderStroke(Space.border, Palette.error),
    ) {
        Icon(painterResource(R.drawable.ic_delete), null, Modifier.size(IconSize.small))
        Spacer(Modifier.width(Space.tight))
        Text(text)
    }
}
