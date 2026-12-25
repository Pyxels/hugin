package de.hugin.app.ui.food

import android.content.res.Resources
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.dayAndLongMonth
import de.hugin.app.ui.health.named
import de.hugin.app.ui.long
import de.hugin.app.ui.plan.inside
import de.hugin.app.ui.short
import de.hugin.app.ui.targets.names
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.Food
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodNames
import de.hugin.bridge.FoodPlace
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.Meal
import de.hugin.bridge.MealOffer
import de.hugin.bridge.OfferDay
import de.hugin.bridge.amountTotal
import de.hugin.bridge.foodPlaces
import de.hugin.bridge.isGram
import java.io.Serializable
import java.time.LocalDate
import java.time.LocalDateTime
import kotlin.math.abs

@get:StringRes
val Meal.label: Int
    get() =
        when (this) {
            Meal.BREAKFAST -> R.string.meal_breakfast
            Meal.LUNCH -> R.string.meal_lunch
            Meal.DINNER -> R.string.meal_dinner
            Meal.SNACKS -> R.string.meal_snacks
        }

@get:DrawableRes
val Meal.icon: Int
    get() =
        when (this) {
            Meal.BREAKFAST -> R.drawable.ic_sunrise
            Meal.LUNCH -> R.drawable.ic_sun
            Meal.DINNER -> R.drawable.ic_moon
            Meal.SNACKS -> R.drawable.ic_cookie
        }

@get:StringRes
val FoodBase.unit: Int
    get() =
        when (this) {
            FoodBase.GRAM -> R.string.food_unit_g
            FoodBase.MILLILITRE -> R.string.food_unit_ml
            FoodBase.PORTION -> R.string.food_unit_portion
        }

/** The unit behind a [quantity] that is still typed; null is any. */
@Composable
fun FoodBase.unitText(quantity: Double?): String =
    if (this == FoodBase.PORTION)
        pluralStringResource(R.plurals.food_unit_portions, if (quantity == 1.0) 1 else 2)
    else stringResource(unit)

/** What the values of a food are for. */
@get:StringRes
val FoodBase.label: Int
    get() =
        when (this) {
            FoodBase.GRAM -> R.string.food_base_g
            FoodBase.MILLILITRE -> R.string.food_base_ml
            FoodBase.PORTION -> R.string.food_base_portion
        }

/** Where a food is logged to, as the screens keep it. */
data class MealOnDay(val day: LocalDate, val meal: Meal) : Serializable {
    constructor(place: FoodPlace) : this(place.day, place.meal)

    val place
        get() = FoodPlace(day, meal)
}

/** The days and meals to log to while none is picked, the one to start with first. */
fun placesAt(now: LocalDateTime): List<MealOnDay> = foodPlaces(now).map(::MealOnDay)

/** Dinner, or on another day than today: Dinner, yesterday */
@Composable
fun FoodPlace.text(today: LocalDate): String {
    val meal = stringResource(meal.label)
    return when (day) {
        today -> meal
        today.minusDays(1) -> stringResource(R.string.meal_yesterday, meal)
        else -> stringResource(R.string.meal_on_day, meal, day.named(today))
    }
}

/** Oats, Skyr, Blueberries and 2 more */
@Composable
fun FoodNames.text(): String {
    val names = names.joinToString()
    return if (more == 0u) names
    else stringResource(R.string.food_names_more, names, more.toString())
}

/** A meal by its foods, a single food with its amount. */
@Composable
fun MealOffer.name(): String {
    val (food, amount) = single ?: return names.text()
    return LocalResources.current.nameAndAmount(food.id, food.name, food.base, amount)
}

/** Skyr, 250 g */
fun Resources.nameAndAmount(
    food: String,
    name: String,
    base: FoodBase,
    amount: FoodAmount,
): String = getString(R.string.food_name_and_amount, name, amount(food, base, amount))

/**
 * Same as yesterday, Tuesday or 8 February, with the meal if it was another one. A single food is
 * only from a day.
 */
@Composable
fun MealOffer.whenText(isToday: Boolean): String {
    val isSame = single == null && !isOtherMeal
    val on =
        when (`when`) {
            OfferDay.SAME_DAY ->
                stringResource(if (isToday) R.string.offer_today else R.string.offer_this_day)
            OfferDay.YESTERDAY ->
                stringResource(
                    if (isSame) R.string.offer_same_yesterday else R.string.offer_yesterday
                )
            OfferDay.DAY_BEFORE ->
                stringResource(
                    if (isSame) R.string.offer_same_day_before else R.string.offer_day_before
                )
            OfferDay.WEEKDAY -> day.dayOfWeek.long()
            OfferDay.DATE -> day.dayAndLongMonth()
        }
    return if (isOtherMeal)
        stringResource(R.string.meal_on_day, on, stringResource(meal.label).inside())
    else on
}

/** Whether it says that it is the meal of the day before. */
val MealOffer.isSameAsBefore
    get() =
        single == null &&
            !isOtherMeal &&
            (`when` == OfferDay.YESTERDAY || `when` == OfferDay.DAY_BEFORE)

/** leaves 190, or 70 over */
@Composable
fun leavesText(left: Int): String = leftText(left, R.string.offer_leaves, R.string.target_over)

/** 190 left, or 70 over */
@Composable
fun leftText(
    left: Int,
    @StringRes under: Int = R.string.target_left,
    @StringRes over: Int = R.string.target_over,
): String = stringResource(if (left < 0) over else under, abs(left).toDouble())

/** 55 left after the plate, or 70 over with the plate */
@Composable
fun afterPlateText(left: Int): String =
    leftText(left, R.string.plate_left_after, R.string.plate_over_with)

/** 1 portion, or 350 g once the dish has a weight */
fun Resources.dishAmount(amount: FoodAmount): String =
    size(if (amount.portion == null) FoodBase.PORTION else FoodBase.GRAM, amount.quantity)

/** Says that something is not logged to today. */
@Composable
fun OtherDay(day: LocalDate) {
    Text(
        day.withWeekday(),
        color = Palette.muted,
        style = MaterialTheme.typography.bodySmall,
    )
}

/** Where the values of a food come from. */
@Composable
fun sourceText(
    isOwn: Boolean,
    isRecipe: Boolean,
    isProduct: Boolean,
    isEstimate: Boolean,
): String =
    stringResource(
        when {
            isOwn -> R.string.food_own
            isRecipe -> R.string.recipe
            isProduct -> R.string.food_source_products
            isEstimate -> R.string.food_source_estimate
            else -> R.string.food_source_bls
        }
    )

@Composable fun Food.sourceText(): String = sourceText(isOwn, isRecipe, isProduct, isEstimate)

/** 150 g */
private fun Resources.size(base: FoodBase, size: Double): String =
    when (base) {
        FoodBase.GRAM -> getString(R.string.food_amount_g, size.short())
        FoodBase.MILLILITRE -> getString(R.string.food_amount_ml, size.short())
        FoodBase.PORTION ->
            getQuantityString(
                R.plurals.food_amount_portions,
                if (size == 1.0) 1 else 2,
                size.short(),
            )
    }

/** 2 x medium, 300 g of the [food] with this id */
fun Resources.amount(food: String, base: FoodBase, amount: FoodAmount): String {
    val total = size(base, amountTotal(amount))
    val portion = amount.portion ?: return total
    if (isGram(food, portion)) return size(FoodBase.GRAM, amount.quantity)
    return getString(
        R.string.food_amount_of_portion,
        amount.quantity.short(),
        portion.name,
        total,
    )
}

/** medium, 150 g */
fun Resources.portion(food: Food, portion: FoodPortion): String =
    if (isGram(food.id, portion)) portion.name
    else getString(R.string.food_portion, portion.name, size(food.base, portion.size))
