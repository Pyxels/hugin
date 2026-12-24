package de.hugin.app.ui.habits

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import de.hugin.app.R
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.bridge.HabitDot

/** The last seven days of a habit, today last. */
@Composable
fun HabitDots(dots: List<HabitDot>, isAvoided: Boolean = false) {
    val description =
        if (isAvoided) {
            val happened = dots.count { it == HabitDot.HAPPENED }
            stringResource(R.string.habit_dots_avoid, happened.toString())
        } else {
            stringResource(R.string.habit_dots, dots.count { it == HabitDot.DONE })
        }
    Row(
        Modifier.clearAndSetSemantics { contentDescription = description },
        horizontalArrangement = Arrangement.spacedBy(ChartMark.dotGap),
    ) {
        dots.forEach { dot ->
            val mark =
                when (dot) {
                    HabitDot.DONE -> Modifier.background(Palette.accent, CircleShape)
                    HabitDot.RING -> Modifier.border(ChartMark.line, Palette.outline, CircleShape)
                    HabitDot.TRACK -> Modifier.background(Palette.track, CircleShape)
                    HabitDot.HAPPENED -> Modifier.background(Palette.muted, MarkShape)
                }
            Box(Modifier.size(ChartMark.marker).then(mark))
        }
    }
}
