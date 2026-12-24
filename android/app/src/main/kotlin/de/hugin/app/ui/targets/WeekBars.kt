package de.hugin.app.ui.targets

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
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
import java.time.DayOfWeek
import kotlin.math.roundToInt

/** Saturday, Sunday */
fun List<DayOfWeek>.names(): String = joinToString { it.long() }

/** The target of the seven days as bars, and the numbers of the higher and the other ones. */
@Composable
fun WeekBars(outlook: TargetOutlook) {
    val most = outlook.week.maxOf { it.kcal }.toDouble()
    Row(Modifier.fillMaxWidth()) {
        outlook.week.forEach { (day, kcal) ->
            val description = stringResource(R.string.target_weekday, day.long(), kcal.toDouble())
            val share = movingShare(kcal.toDouble() / most)
            Column(
                Modifier.weight(1f).clearAndSetSemantics { contentDescription = description },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(ChartMark.dotGap),
            ) {
                Box(Modifier.height(ChartMark.week), contentAlignment = Alignment.BottomCenter) {
                    Box(
                        Modifier.width(ChartMark.weekWidth)
                            .layout { bar, room ->
                                val height = (room.maxHeight * share.value).roundToInt()
                                val placed =
                                    bar.measure(room.copy(minHeight = height, maxHeight = height))
                                layout(placed.width, height) { placed.place(0, 0) }
                            }
                            .background(
                                Palette.accent,
                                RoundedCornerShape(Radius.barEnd, Radius.barEnd),
                            )
                    )
                }
                Text(
                    day.letter(),
                    color = Palette.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
    val (higher, others) = outlook.week.partition { it.isHigher }
    if (higher.isNotEmpty()) {
        Kcal(higher.map { it.day }.names(), higher.first().kcal)
        Kcal(stringResource(R.string.target_other_days), others.first().kcal)
    }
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
