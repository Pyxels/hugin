package de.hugin.app.ui.components

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import de.hugin.app.R
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import java.time.LocalDate
import kotlin.math.abs

/**
 * Lets a tap pick the nearest of the [points] of a chart, whose place is their [x]. TalkBack steps
 * from one to the next, beginning at the latest.
 */
@Composable
fun Modifier.picksPoint(
    description: String,
    points: List<Int>,
    chosen: Int?,
    x: Density.(size: IntSize, point: Int) -> Float,
    onPick: (Int) -> Unit,
): Modifier {
    val earlier = stringResource(R.string.chart_earlier)
    val later = stringResource(R.string.chart_later)
    val pick by rememberUpdatedState(onPick)
    fun step(by: Int): Boolean {
        val at = points.indexOf(chosen)
        val next = points.getOrNull(if (at < 0) points.lastIndex else at + by)
        next?.let(pick)
        return next != null
    }
    return semantics {
            contentDescription = description
            customActions =
                listOf(
                    CustomAccessibilityAction(earlier) { step(-1) },
                    CustomAccessibilityAction(later) { step(1) },
                )
        }
        .pointerInput(points) {
            detectTapGestures { tap ->
                points.minByOrNull { abs(x(size, it) - tap.x) }?.let(pick)
            }
        }
}

/**
 * The days of the point that was picked and its [text], or without [first] how to pick one. As high
 * without one, so that a tap moves nothing. [onOpen] shows a single day.
 */
@Composable
fun ChosenPoint(
    first: LocalDate?,
    last: LocalDate?,
    text: @Composable () -> String,
    onOpen: (LocalDate) -> Unit,
) {
    StartAndEnd(
        Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        end = {
            if (first != null && first == last) {
                TextButton({ onOpen(first) }) { Text(stringResource(R.string.chart_open)) }
            }
        },
    ) {
        if (first == null || last == null) {
            Caption(stringResource(R.string.chart_hint))
            return@StartAndEnd
        }
        Column(Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
            Text(
                if (first == last) first.withWeekday()
                else stringResource(R.string.habits_week_months, first.short(), last.short()),
                style = MaterialTheme.typography.labelLarge,
            )
            Caption(text())
        }
    }
}
