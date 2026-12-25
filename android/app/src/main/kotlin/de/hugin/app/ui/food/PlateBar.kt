package de.hugin.app.ui.food

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import de.hugin.app.FoodLogger
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodPlace
import de.hugin.bridge.PlateView
import java.time.LocalDate

val PlateView.place
    get() = FoodPlace(day, meal)

/** Oats, Skyr, Blueberries, 512 kcal */
@Composable
fun PlateView.about(): String =
    stringResource(
        R.string.food_name_and_amount,
        names.text(),
        stringResource(R.string.food_kcal, totals.kcal),
    )

/**
 * What is on the plate, at the bottom of Add food and My foods; null while it is empty. Opens it
 * and logs it. Only the calories where the screen [isShort] or in large type.
 */
@Composable
fun PlateBar(
    plate: PlateView?,
    logger: FoodLogger,
    today: LocalDate,
    isShort: Boolean,
    onOpen: () -> Unit,
) {
    val isBrief = isShort || isLargeFont()
    Surface(
        color = if (plate == null) Color.Transparent else Palette.surface,
        shadowElevation = if (plate == null) 0.dp else Space.lift,
    ) {
        // Always as high as the system bar, or the list would reach below that without a plate.
        Box(Modifier.navigationBarsPadding()) {
            Appearing(plate) {
                Row(
                    Modifier.fillMaxWidth()
                        .clickable(
                            onClickLabel = stringResource(R.string.plate_open),
                            onClick = onOpen,
                        )
                        .padding(horizontal = Space.screen, vertical = Space.tight),
                    horizontalArrangement = Arrangement.spacedBy(Space.gap),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(
                        Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(Space.tight),
                    ) {
                        FlowRow(
                            Modifier.fillMaxWidth(),
                            horizontalArrangement = ApartWithGap,
                            itemVerticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                stringResource(R.string.food_kcal, it.totals.kcal),
                                style = MaterialTheme.typography.titleMedium,
                            )
                            val count = it.count.toInt()
                            if (!isBrief) {
                                Caption(pluralStringResource(R.plurals.food_count, count, count))
                                it.balance?.kcal?.leftAfter?.let { left ->
                                    Text(
                                        leftText(left),
                                        style = MaterialTheme.typography.labelLarge,
                                    )
                                }
                            }
                        }
                        if (!isBrief) it.balance?.let { balance -> TargetBar(balance.kcal.bar) }
                    }
                    LogButton(it, logger, today)
                }
            }
        }
    }
}

/** The plate in a card or sheet about something else. Opens it and logs it. */
@Composable
fun PlateRow(
    plate: PlateView,
    logger: FoodLogger,
    today: LocalDate,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = MaterialTheme.shapes.small
    Row(
        modifier
            .fillMaxWidth()
            .clip(shape)
            .background(Palette.ground, shape)
            .clickable(onClickLabel = stringResource(R.string.plate_open), onClick = onOpen)
            .padding(start = Space.card, top = Space.gap, end = Space.gap, bottom = Space.gap),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                stringResource(R.string.plate_for, plate.place.text(today)),
                style = MaterialTheme.typography.titleMedium,
            )
            Caption(plate.about())
        }
        LogButton(plate, logger, today)
    }
}

@Composable
private fun LogButton(plate: PlateView, logger: FoodLogger, today: LocalDate) {
    val description = stringResource(R.string.plate_log_to, plate.place.text(today))
    Button(
        { logger.logPlate(plate.place, today) },
        Modifier.heightIn(min = Space.touchTarget).semantics { contentDescription = description },
        enabled = !logger.isLogging,
    ) {
        Text(stringResource(R.string.food_log))
    }
}
