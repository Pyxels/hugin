package de.hugin.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette

/** Progress to a target, [share] from 0 to 1. The numbers stand beside it. */
@Composable
fun ProgressBar(
    share: Double,
    modifier: Modifier = Modifier,
    color: Color = Palette.accent,
    height: Dp = ChartMark.bar,
) {
    Box(modifier.fillMaxWidth().height(height).background(Palette.track, CircleShape)) {
        Box(Modifier.fillMaxWidth(share.toFloat()).fillMaxHeight().background(color, CircleShape))
    }
}

/** One segment for each of [total], the first [done] of them filled. */
@Composable
fun SegmentBar(done: Int, total: Int, modifier: Modifier = Modifier) {
    Row(
        modifier.height(ChartMark.bar),
        horizontalArrangement = Arrangement.spacedBy(ChartMark.segmentGap),
    ) {
        repeat(total) {
            val color = if (it < done) Palette.accent else Palette.track
            Box(Modifier.weight(1f).fillMaxHeight().background(color, CircleShape))
        }
    }
}
