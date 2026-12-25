package de.hugin.app.ui.food

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.LoggedName
import de.hugin.app.NewOnPlate
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.IconAndTextButton
import de.hugin.app.ui.components.withStrong
import de.hugin.app.ui.plan.inside
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.AddToPlate
import de.hugin.bridge.FoodPlace
import de.hugin.bridge.Meal
import de.hugin.bridge.MealOffer
import de.hugin.bridge.OpenMeal

/** Less protein than this would show as 0 g. */
private const val LEAST_PROTEIN = 0.5

/** The offer as it goes on the plate for a [place]. */
fun MealOffer.forPlate(place: FoodPlace): NewOnPlate {
    val food = single
    val name =
        if (food == null) LoggedName.Foods(names)
        else food.food.let { LoggedName.Food(it.id, it.name, it.base, food.amount) }
    return NewOnPlate(AddToPlate.Again(entries), name, place)
}

/** The meal to log now, with the last ones to eat again and the other ways to a food. */
@Composable
fun OpenMealCard(
    open: OpenMeal,
    isToday: Boolean,
    onAdd: (MealOffer) -> Unit,
    onSearch: () -> Unit,
    onBarcode: () -> Unit,
    onDescribe: () -> Unit,
) {
    HuginCard {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painterResource(open.meal.icon),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.muted,
            )
            Text(
                stringResource(open.meal.label),
                Modifier.weight(1f).semantics { heading() },
                style = MaterialTheme.typography.titleMedium,
            )
            if (open.offers.isNotEmpty() && !isLargeFont()) {
                Caption(stringResource(R.string.offers_title))
            }
        }
        Column {
            open.offers.forEachIndexed { index, offer ->
                if (index > 0) HorizontalDivider(color = Palette.track)
                OfferRow(offer, isToday, onAdd = { onAdd(offer) })
            }
        }
        OtherWays(onSearch, onBarcode, onDescribe)
    }
}

@Composable
private fun OtherWays(onSearch: () -> Unit, onBarcode: () -> Unit, onDescribe: () -> Unit) {
    val search =
        @Composable { modifier: Modifier ->
            IconAndTextButton(
                R.drawable.ic_search,
                stringResource(R.string.food_other),
                onSearch,
                modifier,
            )
        }
    val others =
        @Composable { modifier: Modifier ->
            IconAndTextButton(
                R.drawable.ic_barcode,
                stringResource(R.string.barcode),
                onBarcode,
                modifier,
                isTextShown = false,
            )
            IconAndTextButton(
                R.drawable.ic_camera,
                stringResource(R.string.describe),
                onDescribe,
                modifier,
                isTextShown = false,
            )
        }
    if (isLargeFont()) search(Modifier.fillMaxWidth())
    Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
        if (!isLargeFont()) search(Modifier.weight(1f))
        others(if (isLargeFont()) Modifier.weight(1f) else Modifier)
    }
}

/**
 * A meal or food to eat again; the whole row puts it on the plate. With a [meal] it says above the
 * foods which one it is for.
 */
@Composable
fun OfferRow(offer: MealOffer, isToday: Boolean, meal: Meal? = null, onAdd: () -> Unit) {
    val isLarge = isLargeFont()
    val left = offer.leaves?.let { leavesText(it) }
    Row(
        Modifier.fillMaxWidth()
            .clickable(
                onClickLabel = stringResource(R.string.plate_add),
                role = Role.Button,
                onClick = onAdd,
            )
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.gap),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            val on = offer.whenText(isToday)
            if (meal != null) {
                Caption(
                    stringResource(
                        R.string.food_meal_and_amount,
                        stringResource(meal.label),
                        on.inside(),
                    )
                )
            }
            Text(offer.name(), style = MaterialTheme.typography.bodyLarge)
            if (meal == null) When(on, offer)
            if (isLarge) {
                Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                    Kcal(offer.kcal, Modifier.alignByBaseline())
                    left?.let { Caption(it, Modifier.alignByBaseline()) }
                }
            }
        }
        if (!isLarge) {
            Column(horizontalAlignment = Alignment.End) {
                Kcal(offer.kcal)
                left?.let { Caption(it) }
            }
        }
        Icon(
            painterResource(R.drawable.ic_plus_circle),
            contentDescription = null,
            Modifier.size(IconSize.circle),
            tint = Palette.accent,
        )
    }
}

/** Same as yesterday, 39 g protein */
@Composable
private fun When(on: String, offer: MealOffer) {
    val protein =
        offer.protein
            .takeIf { it >= LEAST_PROTEIN }
            ?.let { stringResource(R.string.food_grams_protein, it) }
    val text =
        if (protein == null) on else stringResource(R.string.food_meal_and_amount, on, protein)
    Text(
        if (offer.isSameAsBefore) withStrong(text, on) else withStrong(text, ""),
        color = Palette.muted,
        style = MaterialTheme.typography.bodySmall,
    )
}

@Composable
private fun Kcal(kcal: Double, modifier: Modifier = Modifier) {
    Text(
        stringResource(R.string.food_kcal, kcal),
        modifier,
        style = MaterialTheme.typography.labelLarge,
    )
}
