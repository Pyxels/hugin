package de.hugin.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Alignment.Companion.CenterVertically
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.rememberTextMeasurer
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/**
 * One of a few [options] in a row of equal parts, the [selected] one filled. When a label does not
 * fit its part, they flow like in [PillFlow].
 */
@Composable
fun <T> PillPicker(
    options: List<T>,
    selected: T,
    label: @Composable (T) -> String,
    enabled: Boolean = true,
    onPick: (T) -> Unit,
) {
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelLarge
    val widest = options.map { label(it) }.maxOf { measurer.measure(it, style).size.width }
    val needed = with(LocalDensity.current) { widest.toDp() } + Space.gap * 2
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (needed * options.size > maxWidth) {
            PillFlow(options, selected, label, onPick, enabled)
            return@BoxWithConstraints
        }
        Row(Modifier.fillMaxWidth().selectableGroup()) {
            options.forEach { option ->
                val isSelected = option == selected
                Box(
                    Modifier.weight(1f)
                        .heightIn(min = Space.touchTarget)
                        .clip(CircleShape)
                        .selectable(isSelected, enabled, Role.RadioButton) { onPick(option) },
                    contentAlignment = Alignment.Center,
                ) {
                    Pill(label(option), isSelected, enabled)
                }
            }
        }
    }
}

/** Like [PillPicker] for [options] of any number and length, with [more] actions after them. */
@Composable
fun <T> PillFlow(
    options: List<T>,
    selected: T,
    label: @Composable (T) -> String,
    onPick: (T) -> Unit,
    enabled: Boolean = true,
    more: @Composable () -> Unit = {},
) {
    FlowRow(Modifier.fillMaxWidth().selectableGroup(), itemVerticalAlignment = CenterVertically) {
        options.forEach { option ->
            val isSelected = option == selected
            Box(
                Modifier.sizeIn(Space.touchTarget, Space.touchTarget).clip(CircleShape).selectable(
                    isSelected,
                    enabled,
                    Role.RadioButton,
                ) {
                    onPick(option)
                },
                contentAlignment = Alignment.Center,
            ) {
                Pill(label(option), isSelected, enabled)
            }
        }
        more()
    }
}

@Composable
private fun Pill(text: String, isSelected: Boolean, enabled: Boolean) {
    Text(
        text,
        Modifier.alpha(if (enabled) 1f else DISABLED_ALPHA)
            .background(if (isSelected) Palette.accent else Palette.surface, CircleShape)
            .padding(horizontal = Space.gap, vertical = Space.tight),
        color = if (isSelected) Palette.onAccent else Palette.muted,
        style = MaterialTheme.typography.labelLarge,
    )
}
