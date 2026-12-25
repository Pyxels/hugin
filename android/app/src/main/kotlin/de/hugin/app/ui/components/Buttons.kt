package de.hugin.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/** The one action of a screen or sheet, as wide as it. */
@Composable
fun MainButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    about: String? = null,
    enabled: Boolean = true,
) {
    Button(
        onClick,
        modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        enabled = enabled,
    ) {
        ButtonText(text, about)
    }
}

@Composable
fun LineButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    OutlinedButton(onClick, modifier.heightIn(min = Space.touchTarget), enabled = enabled) {
        ButtonText(text, about = null)
    }
}

/** One of several actions beside each other, filled when it [isMain]. */
@Composable
fun QuietButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    about: String? = null,
    isMain: Boolean = false,
    enabled: Boolean = true,
) {
    QuietButton(onClick, modifier, isMain, enabled) { ButtonText(text, about) }
}

@Composable
private fun QuietButton(
    onClick: () -> Unit,
    modifier: Modifier,
    isMain: Boolean = false,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) {
    Button(
        onClick,
        modifier.heightIn(min = Space.touchTarget),
        enabled = enabled,
        colors =
            if (isMain) ButtonDefaults.buttonColors()
            else ButtonDefaults.buttonColors(Palette.ground, Palette.text),
        // Less than usual at the sides, for long words in large type.
        contentPadding = PaddingValues(horizontal = Space.gap, vertical = Space.tight),
        content = content,
    )
}

/** One of the ways beside each other in a card, with an [icon] before its [text] or alone. */
@Composable
fun IconAndTextButton(
    @DrawableRes icon: Int,
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    isTextShown: Boolean = true,
) {
    QuietButton(onClick, modifier) {
        Icon(
            painterResource(icon),
            contentDescription = text.takeUnless { isTextShown },
            Modifier.size(if (isTextShown) IconSize.small else IconSize.large),
        )
        if (isTextShown) {
            Spacer(Modifier.width(Space.tight))
            Text(text, textAlign = TextAlign.Center)
        }
    }
}

@Composable
private fun ButtonText(text: String, about: String?) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(text, textAlign = TextAlign.Center)
        about?.let {
            Text(it, textAlign = TextAlign.Center, style = MaterialTheme.typography.bodySmall)
        }
    }
}

/** Beside the title of a screen. */
@Composable
fun PillButton(
    text: String,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    color: Color = Palette.surface,
    onClick: () -> Unit,
) {
    Button(
        onClick,
        modifier.heightIn(min = Space.touchTarget),
        shape = CircleShape,
        colors = ButtonDefaults.buttonColors(color, Palette.text),
        contentPadding = PaddingValues(horizontal = Space.card, vertical = Space.tight),
    ) {
        icon?.let {
            Icon(painterResource(it), contentDescription = null, Modifier.size(IconSize.small))
            Spacer(Modifier.width(Space.tight))
        }
        Text(text, style = MaterialTheme.typography.labelLarge)
    }
}

/** Refuse and accept beside each other, or cancel and save. */
@Composable
fun TwoButtons(
    no: String,
    onNo: () -> Unit,
    yes: String,
    onYes: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    canAccept: Boolean = true,
) {
    Row(
        modifier.height(IntrinsicSize.Min),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        val half = Modifier.weight(1f).fillMaxHeight().heightIn(min = Space.touchTarget)
        val padding = PaddingValues(horizontal = Space.gap, vertical = Space.tight)
        OutlinedButton(onNo, half, enabled, contentPadding = padding) {
            ButtonText(no, about = null)
        }
        Button(onYes, half, enabled && canAccept, contentPadding = padding) {
            ButtonText(yes, about = null)
        }
    }
}
