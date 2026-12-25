package de.hugin.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/** Leads to another page, with what is [about] it at the end where there is room. */
@Composable
fun LinkRow(@DrawableRes icon: Int, text: String, about: String? = null, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .clip(MaterialTheme.shapes.small)
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = Palette.text,
        )
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        about?.takeUnless { isLargeFont() }?.let { Caption(it) }
        Chevron()
    }
}

/** The title of a card and what is [about] it at the end. */
@Composable
fun CardTitle(text: String, about: String? = null) {
    StartAndEnd(
        Modifier.fillMaxWidth(),
        end = { about?.let { Caption(it) } },
    ) {
        Text(
            text,
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleMedium,
        )
    }
}
