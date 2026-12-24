package de.hugin.app.ui.food

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.Hugin
import de.hugin.bridge.Meal
import de.hugin.bridge.mealAt
import java.time.LocalDate
import java.time.LocalDateTime

/**
 * Finds a food to log. Plus logs its last amount; the row, or Plus on a food without one, opens the
 * amount sheet with [onOpen]. Stays open for the next food. Without an [initialMeal], day and meal
 * follow the clock until one is picked. Without [onDescribe] there is no key for it.
 */
@Composable
fun AddFoodScreen(
    core: Core,
    logger: FoodLogger,
    finder: ProductFinder,
    initialMeal: MealOnDay?,
    now: LocalDateTime,
    onClose: () -> Unit,
    onOpen: (id: String, MealOnDay) -> Unit,
    onFound: (FoodLookup, MealOnDay) -> Unit,
    onBarcode: (MealOnDay) -> Unit,
    onDescribe: ((MealOnDay) -> Unit)?,
    onNewFood: (MealOnDay, name: String) -> Unit,
    onRecipes: (MealOnDay) -> Unit,
) {
    val today = now.toLocalDate()
    var picked by rememberSaveable { mutableStateOf(initialMeal) }
    val meal = picked ?: MealOnDay(today, mealAt(now.toLocalTime()))
    val snackbar = remember { SnackbarHostState() }
    LogMessages(logger, snackbar)
    finder.OnFound { onFound(it, meal) }
    FoodSearch(
        core,
        finder,
        search = Hugin::searchFoods,
        onAdd = { logger.add(it, meal, today, onAsk = { onOpen(it.id, meal) }) },
        onOpen = { onOpen(it.id, meal) },
        snackbarHost = { SnackbarHost(snackbar) },
        ways =
            listOfNotNull(
                Way(R.drawable.ic_barcode, R.string.barcode) { onBarcode(meal) },
                onDescribe?.let { describe ->
                    Way(R.drawable.ic_camera, R.string.describe) { describe(meal) }
                },
                Way(R.drawable.ic_own_food, R.string.food_own) { onNewFood(meal, it) },
                Way(R.drawable.ic_recipe, R.string.recipe) { onRecipes(meal) },
            ),
        header = { Header(meal, today, onClose, onMeal = { picked = meal.copy(meal = it) }) },
    )
}

/** The title opens the choice of the meal. */
@Composable
private fun Header(
    meal: MealOnDay,
    today: LocalDate,
    onClose: () -> Unit,
    onMeal: (Meal) -> Unit,
) {
    var choosing by remember { mutableStateOf(false) }
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RoundButton(R.drawable.ic_close, stringResource(R.string.food_close), onClose)
        Box {
            Row(
                Modifier.clip(CircleShape)
                    .clickable(onClickLabel = stringResource(R.string.food_change_meal)) {
                        choosing = true
                    }
                    .heightIn(min = Space.touchTarget)
                    .padding(horizontal = Space.tight),
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text(
                        stringResource(R.string.food_add_to, stringResource(meal.meal.label)),
                        Modifier.semantics { heading() },
                        style = MaterialTheme.typography.titleLarge,
                    )
                    if (meal.day != today) OtherDay(meal.day)
                }
                Icon(
                    painterResource(R.drawable.ic_chevron_down),
                    contentDescription = null,
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
            }
            DropdownMenu(choosing, { choosing = false }) {
                Meal.entries.forEach {
                    DropdownMenuItem(
                        text = {
                            Text(
                                stringResource(it.label),
                                style = MaterialTheme.typography.bodyLarge,
                            )
                        },
                        onClick = {
                            onMeal(it)
                            choosing = false
                        },
                        leadingIcon = {
                            Icon(
                                painterResource(it.icon),
                                contentDescription = null,
                                Modifier.size(IconSize.large),
                                tint = if (it == meal.meal) Palette.accent else Palette.muted,
                            )
                        },
                    )
                }
            }
        }
    }
}
