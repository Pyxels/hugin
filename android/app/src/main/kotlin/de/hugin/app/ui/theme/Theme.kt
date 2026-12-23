package de.hugin.app.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable

/** Cards, bars and sheets are white on the ground; the accent is the only brand colour. */
private val Colors =
    lightColorScheme(
        primary = Palette.accent,
        onPrimary = Palette.onAccent,
        primaryContainer = Palette.accent,
        onPrimaryContainer = Palette.onAccent,
        secondary = Palette.accent,
        onSecondary = Palette.onAccent,
        secondaryContainer = Palette.track,
        onSecondaryContainer = Palette.text,
        tertiary = Palette.accent,
        onTertiary = Palette.onAccent,
        tertiaryContainer = Palette.track,
        onTertiaryContainer = Palette.text,
        background = Palette.ground,
        onBackground = Palette.text,
        surface = Palette.ground,
        onSurface = Palette.text,
        surfaceVariant = Palette.track,
        onSurfaceVariant = Palette.muted,
        surfaceContainerLowest = Palette.surface,
        surfaceContainerLow = Palette.surface,
        surfaceContainer = Palette.surface,
        surfaceContainerHigh = Palette.surface,
        surfaceContainerHighest = Palette.surface,
        inverseSurface = Palette.text,
        inverseOnSurface = Palette.surface,
        inversePrimary = Palette.surface,
        error = Palette.error,
        onError = Palette.onAccent,
        outline = Palette.outline,
        outlineVariant = Palette.track,
    )

private val HuginShapes =
    Shapes(
        small = RoundedCornerShape(Radius.tile),
        medium = RoundedCornerShape(Radius.card),
        large = RoundedCornerShape(Radius.card),
    )

/** The Calm look, light only (docs/design/). */
@Composable
fun HuginTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = Colors,
        typography = HuginTypography,
        shapes = HuginShapes,
        content = content,
    )
}
