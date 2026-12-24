package de.hugin.app.ui.targets

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import de.hugin.app.R
import de.hugin.app.ui.components.movingShare
import de.hugin.app.ui.letter
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.TargetOutlook
import de.hugin.bridge.TrainingBar
import java.time.DayOfWeek

/** Saturday, Sunday */
fun List<DayOfWeek>.names(): String = joinToString { it.long() }

/** The target of the seven days as bars. */
@Composable
fun WeekBars(outlook: TargetOutlook) {
    val most = outlook.week.maxOf { it.kcal }.toDouble()
    Row(Modifier.fillMaxWidth()) {
        outlook.week.forEach { (day, kcal) ->
            val description = stringResource(R.string.target_weekday, day.long(), kcal.toDouble())
            DayBar(day, description, kcal.toDouble() / most)
        }
    }
}

/** The numbers of the higher and the other days, nothing without higher ones. */
@Composable
fun HigherAndOthers(outlook: TargetOutlook) {
    val (higher, others) = outlook.week.partition { it.isHigher }
    if (higher.isNotEmpty()) {
        Kcal(higher.map { it.day }.names(), higher.first().kcal)
        Kcal(stringResource(R.string.target_other_days), others.first().kcal)
    }
}

/** The bars of a week with calories for training, which are on top in a colour of their own. */
@Composable
fun TrainingBars(days: List<TrainingBar>) {
    Row(Modifier.fillMaxWidth()) {
        days.forEach {
            val target = stringResource(R.string.target_weekday, it.day.long(), it.kcal.toDouble())
            val description =
                if (it.training == 0) target
                else target + ", " + stringResource(R.string.training_kcal, it.training.toDouble())
            DayBar(it.day, description, it.share, it.trainingShare, trainingColor(it.training))
        }
    }
}

/** What training adds, or what it takes away. */
fun trainingColor(kcal: Int): Color = if (kcal < 0) Palette.track else Palette.accentSoft

/** The bar of one day, up to [share] of the room and with another part up to [topShare] on it. */
@Composable
private fun RowScope.DayBar(
    day: DayOfWeek,
    description: String,
    share: Double,
    topShare: Double = 0.0,
    topColor: Color = Palette.accentSoft,
) {
    val main = movingShare(share)
    val top = movingShare(topShare)
    Column(
        Modifier.weight(1f).clearAndSetSemantics { contentDescription = description },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(ChartMark.dotGap),
    ) {
        Canvas(Modifier.size(ChartMark.weekWidth, ChartMark.week)) {
            val start = size.height * (1 - main.value - top.value)
            val gap = ChartMark.segmentGap.toPx()
            // A small part takes from the main one, to stay visible.
            val room =
                if (top.value == 0f) 0f
                else maxOf(size.height * top.value, ChartMark.barSmall.toPx() + gap)
            bar(Palette.accent, start + room, size.height)
            bar(topColor, start, start + room - gap)
        }
        Text(
            day.letter(),
            color = Palette.muted,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

/** Nothing if the part has no height. */
private fun DrawScope.bar(color: Color, top: Float, bottom: Float) {
    if (top >= bottom) return
    val round = CornerRadius(Radius.barEnd.toPx())
    val shape = RoundRect(0f, top, size.width, bottom, round, round)
    drawPath(Path().apply { addRoundRect(shape) }, color)
}

@Composable
private fun Kcal(days: String, kcal: UInt) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
        Text(
            days,
            Modifier.weight(1f),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
        Text(
            stringResource(R.string.food_kcal, kcal.toDouble()),
            style = MaterialTheme.typography.labelLarge,
        )
    }
}
