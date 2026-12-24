package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import java.time.LocalDate

/** Every recipe, to log like on the Add food screen, and the way to a new one. */
@Composable
fun RecipesScreen(
    core: Core,
    logger: FoodLogger,
    meal: MealOnDay,
    today: LocalDate,
    onBack: () -> Unit,
    onOpen: (id: String) -> Unit,
    onNew: () -> Unit,
) {
    val recipes = core.query { it.recipes() }?.value
    val snackbar = remember { SnackbarHostState() }
    LogMessages(logger, snackbar)
    Scaffold(snackbarHost = { SnackbarHost(snackbar) }) { padding ->
        if (recipes == null) return@Scaffold
        LazyColumn(
            Modifier.fillMaxSize().padding(padding),
            contentPadding = PaddingValues(Space.screen),
        ) {
            item {
                Column(
                    Modifier.padding(bottom = Space.gap),
                    verticalArrangement = Arrangement.spacedBy(Space.gap),
                ) {
                    SubHeader(stringResource(R.string.recipes), onBack) {
                        Column(horizontalAlignment = Alignment.End) {
                            Text(
                                stringResource(
                                    R.string.food_add_to,
                                    stringResource(meal.meal.label),
                                ),
                                color = Palette.muted,
                                style = MaterialTheme.typography.bodySmall,
                            )
                            if (meal.day != today) OtherDay(meal.day)
                        }
                    }
                    NewRecipe(onNew)
                }
            }
            item {
                if (recipes.isEmpty()) NoFoods(stringResource(R.string.recipes_none))
                else ListTitle(stringResource(R.string.recipes))
            }
            itemsIndexed(recipes, key = { _, recipe -> recipe.id }) { index, recipe ->
                FoodRow(
                    recipe,
                    isLast = index == recipes.lastIndex,
                    onAdd = { logger.add(recipe, meal, today, onAsk = { onOpen(recipe.id) }) },
                    onClick = { onOpen(recipe.id) },
                    Modifier.movingRow(this),
                )
            }
        }
    }
}

@Composable
private fun NewRecipe(onClick: () -> Unit) {
    HuginCard(
        onClick = onClick,
        contentPadding = PaddingValues(horizontal = Space.card, vertical = Space.tight),
    ) {
        Row(
            Modifier.heightIn(min = Space.touchTarget),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painterResource(R.drawable.ic_plus),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = Palette.accent,
            )
            Text(stringResource(R.string.recipe_new), style = MaterialTheme.typography.labelLarge)
        }
    }
}
