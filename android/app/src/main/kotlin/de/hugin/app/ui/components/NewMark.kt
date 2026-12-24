package de.hugin.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import de.hugin.app.R
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import kotlin.math.sqrt

/** A dot in a row that has a new answer of the coach. */
@Composable
fun NewMark() {
    val text = stringResource(R.string.coach_new_answer)
    Box(
        Modifier.semantics { contentDescription = text }
            .size(ChartMark.marker)
            .background(Palette.accent, CircleShape)
    )
}

/** Puts the dot at the upper right edge of a round button or a pill, if there [isNew] answer. */
@Composable
fun Modifier.newMark(isNew: Boolean): Modifier {
    if (!isNew) return this
    val text = stringResource(R.string.coach_new_answer)
    return semantics { stateDescription = text }
        .drawWithContent {
            drawContent()
            val radius = ChartMark.marker.toPx() / 2
            val end = size.height / 2
            // Just inside the round edge.
            val out = (end - radius) / sqrt(2f)
            drawCircle(Palette.accent, radius, Offset(size.width - end + out, end - out))
        }
}
