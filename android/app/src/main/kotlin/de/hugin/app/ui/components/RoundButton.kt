package de.hugin.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import kotlinx.coroutines.delay

internal const val DISABLED_ALPHA = 0.38f
private const val HOLD_MILLIS = 400L
private const val REPEAT_MILLIS = 80L

@Composable
fun RoundButton(
    @DrawableRes icon: Int,
    description: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = Space.touchTarget,
    color: Color = Palette.surface,
    contentColor: Color = Palette.text,
    enabled: Boolean = true,
    interactionSource: MutableInteractionSource? = null,
) {
    Surface(
        onClick,
        modifier.size(size),
        enabled = enabled,
        shape = CircleShape,
        color = color,
        contentColor = if (enabled) contentColor else contentColor.copy(alpha = DISABLED_ALPHA),
        shadowElevation = if (enabled) Space.lift else 0.dp,
        interactionSource = interactionSource,
    ) {
        Box(contentAlignment = Alignment.Center) {
            Icon(painterResource(icon), description, Modifier.size(IconSize.large))
        }
    }
}

/** Steps a value: a tap calls [onStep] once, holding repeats it. */
@Composable
fun StepButton(
    @DrawableRes icon: Int,
    description: String,
    enabled: Boolean,
    onStep: () -> Unit,
) {
    val interactions = remember { MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val step by rememberUpdatedState(onStep)
    var held by remember { mutableStateOf(false) }
    LaunchedEffect(pressed) {
        if (!pressed) return@LaunchedEffect
        try {
            delay(HOLD_MILLIS)
            held = true
            while (true) {
                step()
                delay(REPEAT_MILLIS)
            }
        } finally {
            held = false
        }
    }
    RoundButton(
        icon,
        description,
        // Releasing a held button is a click too.
        onClick = { if (!held) step() },
        color = Palette.track,
        enabled = enabled,
        interactionSource = interactions,
    )
}
