package de.hugin.app.ui.food

import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.RoundButton
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.Hugin
import java.time.LocalDate

/**
 * Collects foods on the plate and logs it to the day and meal in the title. Plus adds the last
 * amount of a food; the row, or Plus on a food without one, opens the amount sheet with [onOpen].
 */
@Composable
fun AddFoodScreen(
    core: Core,
    logger: FoodLogger,
    finder: ProductFinder,
    choice: MealChoice,
    today: LocalDate,
    onClose: () -> Unit,
    onOpen: (id: String) -> Unit,
    onFound: (FoodLookup) -> Unit,
    onBarcode: () -> Unit,
    onDescribe: () -> Unit,
    onNewFood: (name: String) -> Unit,
    onRecipes: () -> Unit,
    onPlate: () -> Unit,
) {
    val plate = core.query { it.plateBar() }
    val snackbar = remember { SnackbarHostState() }
    LogMessages(logger, snackbar)
    finder.OnFound(onFound)
    FoodSearch(
        core,
        finder,
        search = Hugin::searchFoods,
        onNewFood = onNewFood,
        onAdd = { logger.add(it, onAsk = { onOpen(it.id) }) },
        onOpen = { onOpen(it.id) },
        plate = plate?.value,
        added = logger.lastAdded,
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = { isShort ->
            if (plate != null) {
                PlateBar(
                    plate.value,
                    logger.isLogging,
                    isShort,
                    onOpen = onPlate,
                    onLog = { logger.logPlate(choice.meal.day, choice.meal.meal, today) },
                )
            }
        },
        ways =
            listOf(
                Way(R.drawable.ic_barcode, R.string.barcode, onBarcode),
                Way(R.drawable.ic_camera, R.string.describe, onDescribe),
                Way(R.drawable.ic_own_food, R.string.food_own) { onNewFood("") },
                Way(R.drawable.ic_recipe, R.string.recipe, onRecipes),
            ),
        header = {
            MealHeader(choice, R.string.food_add_to) {
                RoundButton(R.drawable.ic_close, stringResource(R.string.food_close), onClose)
            }
        },
    )
}
