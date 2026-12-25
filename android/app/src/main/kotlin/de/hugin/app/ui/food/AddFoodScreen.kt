package de.hugin.app.ui.food

import androidx.annotation.StringRes
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.rememberIsOnline
import de.hugin.app.ui.plan.inside
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.FoundFood
import de.hugin.bridge.Meal
import java.time.LocalDateTime

/**
 * Collects foods and meals on the plate for the day and meal in the title. Plus adds the amount of
 * a row; the row, or Plus on a food without an amount, opens the amount sheet with [onOpen]. Photo
 * or text needs a key and a connection, so it says what is missing.
 */
@Composable
fun AddFoodScreen(
    core: Core,
    logger: FoodLogger,
    finder: ProductFinder,
    choice: MealChoice,
    now: LocalDateTime,
    needsKey: Boolean,
    onClose: () -> Unit,
    onOpen: (OpenFood) -> Unit,
    onFound: (FoodLookup) -> Unit,
    onBarcode: () -> Unit,
    onDescribe: () -> Unit,
    onNewFood: (name: String) -> Unit,
    onMyFoods: () -> Unit,
    onPlate: () -> Unit,
) {
    val today = now.toLocalDate()
    val meal = choice.meal
    var showsAll by rememberSaveable { mutableStateOf(false) }
    val start =
        core.query(meal, now, showsAll) {
            val start = it.addFoodStart(meal.place, now.toLocalDate(), now)
            val offers =
                if (showsAll) it.allLastMeals(meal.place, now.toLocalDate(), now) else start.offers
            ToAdd(offers, start.foods, start.hasMore)
        }
    val plate = core.query(now) { it.plateView(now.toLocalDate(), now) }
    val left = core.query(meal.day, now) { it.kcalLeft(meal.day, now.toLocalDate(), now) }
    val isOnline = rememberIsOnline()
    val snackbar = remember { SnackbarHostState() }
    LogMessages(logger, snackbar)
    finder.OnFound(onFound)
    FoodSearch(
        core,
        finder,
        start?.value,
        search = { hugin, text ->
            hugin.searchFood(text, meal.place, now.toLocalDate(), now).let {
                ToAdd(it.meals, it.foods)
            }
        },
        onAdd = { food ->
            food.forPlate(meal.place)?.let { logger.add(it, today) }
                ?: run { if (!logger.isSettling) onOpen(food.toOpen()) }
        },
        onOpen = { onOpen(it.toOpen()) },
        onNewFood = onNewFood,
        on = meal,
        meals =
            MealsInSearch(
                stringResource(meal.meal.lastOnes),
                isToday = meal.day == today,
                showsAll,
                onShowAll = { showsAll = it },
                onAdd = { logger.add(it.forPlate(meal.place), today) },
            ),
        title = meal.meal.often(),
        hint = R.string.food_search_meals,
        plate = plate?.value,
        added = logger.lastAdded,
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = { isShort ->
            if (plate != null) PlateBar(plate.value, logger, today, isShort, onPlate)
        },
        ways =
            listOf(
                Way(R.drawable.ic_barcode, R.string.barcode, onClick = onBarcode),
                Way(
                    R.drawable.ic_camera,
                    R.string.describe,
                    when {
                        needsKey -> R.string.describe_needs_key
                        !isOnline -> R.string.no_connection
                        else -> null
                    },
                    onDescribe,
                ),
                Way(R.drawable.ic_own_food, R.string.food_own_all, onClick = onMyFoods),
            ),
        header = {
            MealHeader(choice, left?.value) {
                RoundButton(R.drawable.ic_close, stringResource(R.string.food_close), onClose)
            }
        },
    )
}

/** With the amount that was typed. */
fun FoundFood.toOpen() = OpenFood(id, typed?.let { SavedAmount(it.amount) })

@get:StringRes
private val Meal.lastOnes: Int
    get() =
        when (this) {
            Meal.BREAKFAST -> R.string.offers_breakfast
            Meal.LUNCH -> R.string.offers_lunch
            Meal.DINNER -> R.string.offers_dinner
            Meal.SNACKS -> R.string.offers_snacks
        }

@Composable
private fun Meal.often(): String =
    if (this == Meal.SNACKS) stringResource(R.string.food_often_snacks)
    else stringResource(R.string.food_often, stringResource(label).inside())
