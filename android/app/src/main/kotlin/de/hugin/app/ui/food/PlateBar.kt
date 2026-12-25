package de.hugin.app.ui.food

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import de.hugin.app.FoodLogger
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlateBar
import java.time.LocalDate

/**
 * What is on the plate, at the bottom of Add food and My foods; null while it is empty. Opens it
 * and logs it to the [meal]. Only the calories where the screen [isShort].
 */
@Composable
fun PlateBar(
    plate: PlateBar?,
    logger: FoodLogger,
    meal: MealOnDay,
    today: LocalDate,
    isShort: Boolean,
    onOpen: () -> Unit,
) {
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
                    Column(Modifier.weight(1f)) {
                        Text(
                            stringResource(R.string.food_kcal, it.kcal),
                            style = MaterialTheme.typography.titleMedium,
                        )
                        val count = it.count.toInt()
                        if (!isShort) {
                            Caption(pluralStringResource(R.plurals.plate_foods, count, count))
                        }
                    }
                    Chevron()
                    Button(
                        { logger.logPlate(meal.day, meal.meal, today) },
                        Modifier.heightIn(min = Space.touchTarget),
                        enabled = !logger.isLogging,
                    ) {
                        Text(stringResource(R.string.food_log))
                    }
                }
            }
        }
    }
}

/** Says on Today and Food that [count] foods still have to be logged, and opens the plate. */
@Composable
fun PlateNote(count: Int, onOpen: () -> Unit) {
    HuginCard(
        onClick = onOpen,
        contentPadding = PaddingValues(horizontal = Space.card, vertical = Space.tight),
    ) {
        Row(
            Modifier.heightIn(min = Space.touchTarget),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                pluralStringResource(R.plurals.plate_not_logged, count, count),
                Modifier.weight(1f),
                style = MaterialTheme.typography.labelLarge,
            )
            Chevron()
        }
    }
}

@Composable
private fun Chevron() {
    Icon(
        painterResource(R.drawable.ic_chevron_right),
        contentDescription = null,
        Modifier.size(IconSize.small),
        tint = Palette.muted,
    )
}
