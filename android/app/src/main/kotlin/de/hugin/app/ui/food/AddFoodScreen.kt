package de.hugin.app.ui.food

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import de.hugin.app.query
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.health.named
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.Hugin
import de.hugin.bridge.Meal
import java.time.LocalDateTime

/**
 * Collects foods on the plate and logs it to the day and meal in the title. Plus adds the last
 * amount of a food; the row, or Plus on a food without one, opens the amount sheet with [onOpen].
 * [onPlate] gets what is picked. Without an [initialMeal], day and meal follow the clock until one
 * is picked. After midnight there is a choice of two days, unless the [initialMeal] is on another
 * day than today. Without [onDescribe] there is no key for it.
 */
@Composable
fun AddFoodScreen(
    core: Core,
    logger: FoodLogger,
    finder: ProductFinder,
    initialMeal: MealOnDay?,
    now: LocalDateTime,
    onClose: () -> Unit,
    onOpen: (id: String) -> Unit,
    onFound: (FoodLookup) -> Unit,
    onBarcode: () -> Unit,
    onDescribe: (() -> Unit)?,
    onNewFood: (name: String) -> Unit,
    onRecipes: () -> Unit,
    onPlate: (MealOnDay?) -> Unit,
) {
    val today = now.toLocalDate()
    var picked by rememberSaveable { mutableStateOf(initialMeal) }
    var isMealPicked by rememberSaveable { mutableStateOf(initialMeal != null) }
    val places = remember(now) { placesAt(now) }
    val meal = picked ?: places.first()
    val plate = core.query { it.plateBar() }
    val snackbar = remember { SnackbarHostState() }
    LogMessages(logger, snackbar)
    finder.OnFound(onFound)
    FoodSearch(
        core,
        finder,
        search = Hugin::searchFoods,
        onAdd = { logger.add(it, onAsk = { onOpen(it.id) }) },
        onOpen = { onOpen(it.id) },
        plate = plate?.value,
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = {
            if (plate != null) {
                PlateBar(
                    plate.value,
                    logger.isLogging,
                    onOpen = { onPlate(picked) },
                    onLog = { logger.logPlate(meal.day, meal.meal, today) },
                )
            }
        },
        ways =
            listOfNotNull(
                Way(R.drawable.ic_barcode, R.string.barcode) { onBarcode() },
                onDescribe?.let { describe ->
                    Way(R.drawable.ic_camera, R.string.describe) { describe() }
                },
                Way(R.drawable.ic_own_food, R.string.food_own) { onNewFood(it) },
                Way(R.drawable.ic_recipe, R.string.recipe) { onRecipes() },
            ),
        header = {
            val isForToday = initialMeal == null || initialMeal.day == today
            val hasDays = isForToday && places.size > 1 && places.any { it.day == meal.day }
            Header(
                meal,
                isDayNamed = meal.day != today && !hasDays,
                onClose,
                onMeal = {
                    picked = meal.copy(meal = it)
                    isMealPicked = true
                },
            )
            if (hasDays) {
                PillPicker(
                    places.map { it.day },
                    meal.day,
                    { it.named(today) },
                ) { day ->
                    picked =
                        if (isMealPicked) meal.copy(day = day) else places.first { it.day == day }
                }
            }
        },
    )
}

/** The title opens the choice of the meal. */
@Composable
private fun Header(
    meal: MealOnDay,
    isDayNamed: Boolean,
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
                Modifier.clip(MaterialTheme.shapes.small)
                    .clickable(onClickLabel = stringResource(R.string.food_change_meal)) {
                        choosing = true
                    }
                    .heightIn(min = Space.touchTarget)
                    .padding(horizontal = Space.tight),
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f, fill = false)) {
                    Text(
                        stringResource(R.string.food_add_to, stringResource(meal.meal.label)),
                        Modifier.semantics { heading() },
                        style = MaterialTheme.typography.titleLarge,
                    )
                    if (isDayNamed) OtherDay(meal.day)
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
