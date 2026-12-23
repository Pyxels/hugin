package de.hugin.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/** One of a few [options] in a row, the [selected] one filled. */
@Composable
fun <T> PillPicker(
    options: List<T>,
    selected: T,
    label: @Composable (T) -> String,
    onPick: (T) -> Unit,
) {
    Row(Modifier.fillMaxWidth().selectableGroup()) {
        options.forEach { option ->
            val isSelected = option == selected
            Box(
                Modifier.weight(1f).heightIn(min = Space.touchTarget).clip(CircleShape).selectable(
                    isSelected,
                    role = Role.RadioButton,
                ) {
                    onPick(option)
                },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    label(option),
                    Modifier.background(
                            if (isSelected) Palette.accent else Palette.surface,
                            CircleShape,
                        )
                        .padding(horizontal = Space.gap, vertical = Space.tight),
                    color = if (isSelected) Palette.onAccent else Palette.muted,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
    }
}
