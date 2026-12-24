package de.hugin.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import de.hugin.app.ui.letter
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import java.time.DayOfWeek

/** Any of the seven weekdays, the [selected] ones filled. */
@Composable
fun WeekdayPicker(
    selected: List<DayOfWeek>,
    onToggle: (DayOfWeek) -> Unit,
    isEnabled: (DayOfWeek) -> Boolean = { true },
    isError: Boolean = false,
) {
    Row(Modifier.fillMaxWidth()) {
        DayOfWeek.entries.forEach { day ->
            val isSelected = day in selected
            val enabled = isEnabled(day)
            Box(
                Modifier.weight(1f)
                    .heightIn(min = Space.touchTarget)
                    .clip(CircleShape)
                    .toggleable(isSelected, enabled, Role.Checkbox) { onToggle(day) }
                    .semantics { contentDescription = day.long() }
                    .alpha(if (enabled) 1f else DISABLED_ALPHA),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    Modifier.size(ChartMark.ring)
                        .background(
                            if (isSelected) Palette.accent else Palette.track,
                            CircleShape,
                        )
                        .then(
                            if (isError) Modifier.border(Space.border, Palette.error, CircleShape)
                            else Modifier
                        ),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        day.letter(),
                        color = if (isSelected) Palette.onAccent else Palette.muted,
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
        }
    }
}
