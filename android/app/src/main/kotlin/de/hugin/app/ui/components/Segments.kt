package de.hugin.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/**
 * One of two or three [options] on a common [ground], with a [mark] after its word. [spoken] is the
 * whole word for TalkBack where [label] shortens it.
 */
@Composable
fun <T> Segments(
    options: List<T>,
    selected: T,
    label: @Composable (T) -> String,
    onPick: (T) -> Unit,
    modifier: Modifier = Modifier,
    ground: Color = Palette.surface,
    spoken: @Composable (T) -> String = label,
    mark: (@Composable (T) -> Unit)? = null,
) {
    Row(
        modifier
            .fillMaxWidth()
            .background(ground, CircleShape)
            .padding(ChartMark.line)
            .height(IntrinsicSize.Min)
            .selectableGroup()
    ) {
        options.forEach { option ->
            val isSelected = option == selected
            val description = spoken(option)
            Row(
                Modifier.weight(1f)
                    .fillMaxHeight()
                    .heightIn(min = Space.touchTarget)
                    .clip(CircleShape)
                    .background(if (isSelected) Palette.accent else Color.Transparent)
                    .selectable(isSelected, role = Role.RadioButton) { onPick(option) }
                    .padding(horizontal = Space.tight),
                horizontalArrangement =
                    Arrangement.spacedBy(Space.gap, Alignment.CenterHorizontally),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    label(option),
                    Modifier.weight(1f, fill = false).semantics {
                        contentDescription = description
                    },
                    color = if (isSelected) Palette.onAccent else Palette.muted,
                    textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.labelLarge,
                )
                mark?.invoke(option)
            }
        }
    }
}
