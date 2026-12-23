package de.hugin.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space

/** A white card on the ground; the whole card is the button when it has [onClick]. */
@Composable
fun HuginCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    contentPadding: PaddingValues = PaddingValues(Space.card),
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = MaterialTheme.shapes.medium
    val body =
        @Composable {
            Column(
                Modifier.fillMaxWidth().padding(contentPadding),
                verticalArrangement = Arrangement.spacedBy(Space.tight),
                content = content,
            )
        }
    if (onClick == null) {
        Surface(modifier, shape, Palette.surface, shadowElevation = Space.lift, content = body)
    } else {
        Surface(
            onClick,
            modifier,
            shape = shape,
            color = Palette.surface,
            shadowElevation = Space.lift,
            content = body,
        )
    }
}

/** What a card or a number in it is about. */
@Composable
fun CardLabel(@DrawableRes icon: Int, text: String, modifier: Modifier = Modifier) {
    Row(
        modifier,
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = Palette.muted,
        )
        Text(text, color = Palette.muted, style = MaterialTheme.typography.bodyMedium)
    }
}

/** One row of a card that is drawn row by row, so that a long one scrolls lazily. */
fun Modifier.cardRow(isFirst: Boolean, isLast: Boolean): Modifier {
    val top = if (isFirst) Radius.card else 0.dp
    val bottom = if (isLast) Radius.card else 0.dp
    return clip(RoundedCornerShape(top, top, bottom, bottom)).background(Palette.surface)
}
