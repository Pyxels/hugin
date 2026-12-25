package de.hugin.app.ui.food

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodNow
import de.hugin.bridge.dayAt
import java.time.LocalDate
import java.time.LocalDateTime

/**
 * What the centre "+" logs, above it the plate, or else the last one of the meal of the time it was
 * opened at.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AddSheet(
    core: Core,
    logger: FoodLogger,
    now: LocalDateTime,
    onOpenPlate: () -> Unit,
    onFood: () -> Unit,
    onWeight: () -> Unit,
    onClose: () -> Unit,
) {
    val today = dayAt(now)
    // Read before the sheet opens, or it would grow under the finger.
    val openedAt = rememberSaveable { now }
    val food = core.query(today, openedAt) { it.foodNow(today, openedAt) }?.value ?: return
    HuginSheet(onClose) {
        FoodNowRow(food, logger, today, onOpenPlate)
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            Tile(R.drawable.ic_weight, stringResource(R.string.weight), onWeight)
            Tile(R.drawable.ic_food, stringResource(R.string.food), onFood)
        }
    }
}

@Composable
private fun RowScope.Tile(@DrawableRes icon: Int, label: String, onClick: () -> Unit) {
    Surface(
        onClick,
        Modifier.weight(1f),
        shape = MaterialTheme.shapes.small,
        color = Palette.ground,
    ) {
        Column(
            Modifier.fillMaxWidth().padding(Space.card),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Space.tight),
        ) {
            Icon(
                painterResource(icon),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = Palette.accent,
            )
            Text(label, style = MaterialTheme.typography.labelLarge)
        }
    }
}

/** The waiting plate, or the offer for the meal of the time, while there is one of them. */
@Composable
fun FoodNowRow(food: FoodNow, logger: FoodLogger, today: LocalDate, onOpenPlate: () -> Unit) {
    val plate = food.plate
    val offer = food.offer
    // A tap leaves another button in its place.
    Column(Modifier.ignoringTapsAfter(plate == null, SETTLE_MILLIS)) {
        when {
            plate != null -> PlateRow(plate, logger, today, onOpenPlate)
            offer != null ->
                OfferRow(offer, isToday = food.place.day == today, food.place.meal) {
                    logger.add(offer.forPlate(food.place), today)
                }
        }
    }
}
