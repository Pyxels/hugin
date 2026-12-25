package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Box
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.MenuItem
import de.hugin.app.ui.components.PillButton
import de.hugin.app.ui.components.SubHeader
import de.hugin.bridge.Hugin

/**
 * The own foods and recipes, to add to the plate like on the Add food screen. The amount sheet that
 * [onOpen] shows leads to their forms.
 */
@Composable
fun MyFoodsScreen(
    core: Core,
    logger: FoodLogger,
    onBack: () -> Unit,
    onOpen: (id: String) -> Unit,
    onNewFood: (name: String) -> Unit,
    onNewRecipe: () -> Unit,
) {
    val plate = core.query { it.plateBar() }?.value
    val snackbar = remember { SnackbarHostState() }
    LogMessages(logger, snackbar)
    FoodSearch(
        core,
        finder = null,
        search = Hugin::searchMyFoods,
        onAdd = { logger.add(it, onAsk = { onOpen(it.id) }) },
        onOpen = { onOpen(it.id) },
        onNewFood = onNewFood,
        title = R.string.food_own_by_name,
        none = R.string.food_own_none,
        isInFixedOrder = true,
        plate = plate,
        added = logger.lastAdded,
        snackbarHost = { SnackbarHost(snackbar) },
        header = {
            SubHeader(stringResource(R.string.food_own_all), onBack) {
                New(onFood = { onNewFood("") }, onNewRecipe)
            }
        },
    )
}

@Composable
private fun New(onFood: () -> Unit, onRecipe: () -> Unit) {
    var isOpen by remember { mutableStateOf(false) }
    Box {
        PillButton(stringResource(R.string.food_own_add), icon = R.drawable.ic_plus) {
            isOpen = true
        }
        DropdownMenu(isOpen, { isOpen = false }) {
            MenuItem(R.drawable.ic_own_food, stringResource(R.string.food_own_new)) {
                isOpen = false
                onFood()
            }
            MenuItem(R.drawable.ic_recipe, stringResource(R.string.recipe_new)) {
                isOpen = false
                onRecipe()
            }
        }
    }
}
