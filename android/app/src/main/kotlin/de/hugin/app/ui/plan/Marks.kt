package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.components.movingShare
import de.hugin.app.ui.duration
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.SeasonMark
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.bridge.PlanBar
import de.hugin.bridge.PlanEasyShare
import de.hugin.bridge.PlanGrowth
import de.hugin.bridge.PlanLoad

/** The effort icon is this many units wide and high. */
private const val EFFORT = 11f

/** Three bars that grow, all filled for [isHard] and only the first for easy. */
@Composable
fun EffortIcon(isHard: Boolean, modifier: Modifier = Modifier, size: Dp = IconSize.small) {
    Canvas(modifier.size(size)) {
        val unit = this.size.width / EFFORT
        listOf(
                Palette.effortEasy to 4f,
                (if (isHard) Palette.effortMedium else Palette.otherSport) to 7f,
                (if (isHard) Palette.effortHard else Palette.otherSport) to 10f,
            )
            .forEachIndexed { index, (color, height) ->
                drawRoundRect(
                    color,
                    Offset(index * 4 * unit, (EFFORT - height) * unit),
                    Size(3 * unit, height * unit),
                    CornerRadius(unit),
                )
            }
    }
}

/** An icon in a circle, half as large as it. */
@Composable
fun CircleIcon(
    @DrawableRes icon: Int,
    size: Dp = SeasonMark.circle,
    color: Color = Palette.track,
    tint: Color = Palette.text,
) {
    Box(Modifier.size(size).background(color, CircleShape), contentAlignment = Alignment.Center) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(size / 2),
            tint = tint,
        )
    }
}

/** Time that was moved here from a missed workout. */
fun DrawScope.drawMoved(topLeft: Offset, size: Size, corner: Float) =
    drawStripes(topLeft, size, corner, Palette.movedGround, Palette.accent, WeekMark.stripe)

/** The ground of days off. */
fun Modifier.timeOffGround(corner: Dp = Radius.tile): Modifier = drawBehind {
    drawStripes(
        Offset.Zero,
        size,
        corner.toPx(),
        Palette.track,
        Palette.otherSport,
        WeekMark.stripe,
    )
}

/** Slanted lines, [step] apart along an edge and a third as wide, over the [ground]. */
internal fun DrawScope.drawStripes(
    topLeft: Offset,
    size: Size,
    corner: Float,
    ground: Color,
    color: Color,
    step: Dp,
) {
    val shape = RoundRect(Rect(topLeft, size), CornerRadius(minOf(corner, size.height / 2)))
    clipPath(Path().apply { addRoundRect(shape) }) {
        drawRect(ground, topLeft, size)
        var x = topLeft.x
        while (x < topLeft.x + size.width + size.height) {
            drawLine(
                color,
                Offset(x, topLeft.y),
                Offset(x - size.height, topLeft.y + size.height),
                step.toPx() / 3,
            )
            x += step.toPx()
        }
    }
}

/** What is done and planned of a goal, with a line at the goal if more is planned. */
@Composable
fun GoalBar(bar: PlanBar, height: Dp, modifier: Modifier = Modifier) {
    SplitBar(
        listOf(bar.doneShare to Palette.accent, bar.plannedShare to Palette.accentSoft),
        height,
        modifier,
        mark = bar.goalShare,
    )
}

/** How long the parts of the scale are, with their colours and words. */
private fun PlanLoad.parts(): List<Triple<Float, Color, Int>> =
    listOf(
        Triple(steadyUntil.toFloat(), Palette.accentSoft, R.string.plan_load_steady),
        Triple(
            (risingUntil - steadyUntil).toFloat(),
            Palette.otherSport,
            R.string.plan_load_rising,
        ),
        Triple((1 - risingUntil).toFloat(), Palette.outline, R.string.plan_load_too_fast),
    )

/** Whether training grows too fast, as a dot on a scale. The words beside it say it too. */
@Composable
fun LoadScale(load: PlanLoad) {
    val dot = if (load.growth == PlanGrowth.STEADY) Palette.text else Palette.signalAmber
    val position = movingShare(load.position)
    val parts = load.parts()
    Column(
        Modifier.fillMaxWidth().clearAndSetSemantics {},
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        Canvas(Modifier.fillMaxWidth().height(IconSize.small)) {
            val bar = ChartMark.barLarge.toPx()
            val gap = ChartMark.segmentGap.toPx()
            var start = 0f
            parts.forEach { (share, color) ->
                val width = size.width * share
                drawRoundRect(
                    color,
                    Offset(start, (size.height - bar) / 2),
                    Size(width - gap, bar),
                    CornerRadius(bar / 2),
                )
                start += width
            }
            val radius = size.height / 2 - gap
            val x = (size.width * position.value).coerceIn(radius, size.width - radius)
            drawCircle(Palette.surface, radius + gap, Offset(x, size.height / 2))
            drawCircle(dot, radius, Offset(x, size.height / 2))
        }
        Row(Modifier.fillMaxWidth()) {
            parts.forEach { (share, _, word) ->
                Caption(
                    stringResource(word),
                    Modifier.weight(share),
                    textAlign = TextAlign.Center,
                )
            }
        }
    }
}

/** What a colour of a bar stands for, with its number. */
@Composable
fun BarKey(color: Color, text: String) {
    Row(
        Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(ChartMark.marker).background(color, CircleShape))
        Text(text, color = Palette.muted, style = MaterialTheme.typography.titleSmall)
    }
}

/** How long the heart rate was easy, medium and hard, with a [mark] at the least that is easy. */
@Composable
fun EffortBar(share: PlanEasyShare, mark: Double? = null) {
    SplitBar(
        listOf(
            share.easy.share to Palette.effortEasy,
            share.medium.share to Palette.effortMedium,
            share.hard.share to Palette.effortHard,
        ),
        ChartMark.barLarge,
        mark = mark,
    )
}

/** 28 min easy, 7 min medium, 17 min hard */
@Composable
fun EffortKeys(share: PlanEasyShare) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
        listOf(
                Triple(share.easy, Palette.effortEasy, R.string.plan_effort_easy),
                Triple(share.medium, Palette.effortMedium, R.string.plan_effort_medium),
                Triple(share.hard, Palette.effortHard, R.string.plan_effort_hard),
            )
            .filter { (zones) -> zones.minutes > 0u }
            .forEach { (zones, color, text) ->
                BarKey(color, stringResource(text, duration(zones.minutes)))
            }
    }
}
