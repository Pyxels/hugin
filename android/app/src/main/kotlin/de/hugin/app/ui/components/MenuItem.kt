package de.hugin.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.size
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette

/** A row in a dropdown menu. */
@Composable
fun MenuItem(
    @DrawableRes icon: Int,
    text: String,
    tint: Color = Palette.muted,
    onClick: () -> Unit,
) {
    DropdownMenuItem(
        text = { Text(text, style = MaterialTheme.typography.bodyLarge) },
        onClick = onClick,
        leadingIcon = {
            Icon(
                painterResource(icon),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = tint,
            )
        },
    )
}
