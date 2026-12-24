package de.hugin.app.ui.habits

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.core.view.HapticFeedbackConstantsCompat
import androidx.core.view.ViewCompat
import de.hugin.app.R
import de.hugin.app.ui.components.movingShare
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/** The room a [HabitCircle] of [size] has around it inside its touch target. */
fun circleInset(size: Dp): Dp = (Space.touchTarget - size) / 2

/** Completes the day of a habit, or clears it when [done]. A future day has no such button. */
@Composable
fun HabitCircle(
    name: String,
    done: Boolean,
    enabled: Boolean,
    onTick: (Boolean) -> Unit,
    size: Dp = IconSize.circle,
) {
    val description =
        stringResource(if (done) R.string.habit_undo else R.string.habit_complete, name)
    val view = LocalView.current
    val filled = movingShare(if (done) 1.0 else 0.0)
    Box(
        Modifier.size(Space.touchTarget)
            .clip(CircleShape)
            .clickable(enabled, role = Role.Button) {
                // Falls back to a key press before Android 11.
                if (!done)
                    ViewCompat.performHapticFeedback(view, HapticFeedbackConstantsCompat.CONFIRM)
                onTick(!done)
            }
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        val color = if (enabled) Palette.outline else Palette.track
        Icon(
            painterResource(R.drawable.ic_done),
            contentDescription = null,
            Modifier.size(size)
                .drawBehind {
                    val radius = this.size.width / 2
                    val line = ChartMark.line.toPx()
                    if (filled.value < 1) drawCircle(color, radius - line / 2, style = Stroke(line))
                    drawCircle(Palette.accent, radius * filled.value)
                }
                .graphicsLayer { alpha = filled.value },
            tint = Palette.onAccent,
        )
    }
}
