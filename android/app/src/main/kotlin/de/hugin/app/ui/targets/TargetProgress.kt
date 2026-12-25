package de.hugin.app.ui.targets

import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.movingShare
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.DayTarget
import de.hugin.bridge.FoodTotals
import de.hugin.bridge.MacroTarget
import kotlin.math.abs

/** What is left of today as a ring, and the macros as bars; [totals] is null without entries. */
@Composable
fun TargetProgress(totals: FoodTotals?, target: DayTarget) {
    // The ring grows with the number in it. When that leaves no room beside it, the bars go below.
    val ring = ChartMark.ringLarge * LocalDensity.current.fontScale.coerceAtLeast(1f)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (maxWidth >= ring * 2 + Space.card) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.card),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RingAndTraining(target, ring)
                MacroTargets(totals, target, Modifier.weight(1f))
            }
        } else {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                RingAndTraining(target, ring)
                MacroTargets(totals, target)
            }
        }
    }
}

/**
 * What training changes belongs to the calories, so it is right below them. As wide as the ring:
 * what appears would take all the room of the macros.
 */
@Composable
private fun RingAndTraining(target: DayTarget, size: Dp) {
    Column(Modifier.width(size)) {
        Ring(target, size)
        Appearing(target.training.takeIf { it != 0 }, above = Space.tight) {
            Caption(
                stringResource(R.string.training_kcal, it.toDouble()),
                Modifier.fillMaxWidth(),
                TextAlign.Center,
            )
        }
    }
}

@Composable
private fun Ring(target: DayTarget, size: Dp) {
    val share = movingShare(target.share)
    Box(Modifier.size(size), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val line = ChartMark.barLarge.toPx()
            val stroke = Stroke(line, cap = StrokeCap.Round)
            val area = Size(this.size.width - line, this.size.height - line)
            drawCircle(Palette.track, area.width / 2, style = stroke)
            // A round end would show as a dot when nothing is eaten.
            if (share.value > 0) {
                val angle = 360 * share.value
                val corner = Offset(line / 2, line / 2)
                drawArc(Palette.accent, -90f, angle, false, corner, area, style = stroke)
            }
        }
        Column(
            Modifier.semantics(mergeDescendants = true) {},
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Icon(
                painterResource(R.drawable.ic_flame),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.accent,
            )
            Text(
                stringResource(R.string.food_kcal_number, abs(target.left).toDouble()),
                style = MaterialTheme.typography.headlineMedium,
            )
            Text(
                stringResource(
                    if (target.left < 0) R.string.target_kcal_over else R.string.target_kcal_left
                ),
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}

/** The macros of a day beside their targets, as bars. */
@Composable
fun MacroTargets(totals: FoodTotals?, target: DayTarget, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Space.gap)) {
        Macro(R.string.food_protein, totals?.protein, target.protein, Palette.protein)
        Macro(R.string.food_carbs, totals?.carbs, target.carbs, Palette.carbs)
        Macro(R.string.food_fat, totals?.fat, target.fat, Palette.fat)
    }
}

@Composable
private fun Macro(@StringRes name: Int, eaten: Double?, target: MacroTarget, color: Color) {
    Column(
        Modifier.semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(ChartMark.dotGap),
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(stringResource(name), style = MaterialTheme.typography.bodyMedium)
            Text(
                stringResource(R.string.target_macro, eaten ?: 0.0, target.grams.toDouble()),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        ProgressBar(target.share, color = color)
    }
}
