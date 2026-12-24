package de.hugin.app.ui.food

import android.content.res.Resources
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.Food
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.Meal
import de.hugin.bridge.amountTotal
import de.hugin.bridge.foodPlaces
import de.hugin.bridge.isGram
import java.io.Serializable
import java.time.LocalDate
import java.time.LocalDateTime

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

/** Where a food is logged to. */
data class MealOnDay(val day: LocalDate, val meal: Meal) : Serializable

/** The days and meals to log to while none is picked, the one to start with first. */
fun placesAt(now: LocalDateTime): List<MealOnDay> =
    foodPlaces(now).map { MealOnDay(it.day, it.meal) }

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
