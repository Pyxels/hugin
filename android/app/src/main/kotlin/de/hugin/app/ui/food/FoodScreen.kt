package de.hugin.app.ui.food

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.CardsBelow
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.components.MenuItem
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.targets.DoubtCard
import de.hugin.app.ui.targets.MarkCard
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodEntry
import de.hugin.bridge.Meal
import de.hugin.bridge.MealLog
import java.time.LocalDate

/**
 * The log of a day by meal. The arrows go to other days, up to today. After a meal became a recipe,
 * [isRecipeSaved] until [onRecipeSeen], it offers to open that.
 */
@Composable
fun FoodScreen(
    core: Core,
    today: LocalDate,
    bottomBar: @Composable () -> Unit,
    onAdd: (LocalDate, Meal) -> Unit,
    onRepeat: (LocalDate, Meal) -> Unit,
    onOpen: (entryId: String, LocalDate) -> Unit,
    onOpenTargets: () -> Unit,
    onOpenPlate: () -> Unit,
    onOpenTraining: (LocalDate) -> Unit,
    onSaveAsRecipe: (LocalDate, Meal) -> Unit,
    isRecipeSaved: Boolean,
    onOpenRecipe: () -> Unit,
    onRecipeSeen: () -> Unit,
) {
    // Null is today, also after midnight.
    var picked by rememberSaveable { mutableStateOf<LocalDate?>(null) }
    val day = picked?.takeIf { it < today } ?: today
    var showsAll by rememberSaveable { mutableStateOf(false) }
    val loaded = core.query(day, today) { day to it.foodDay(day, today) }
    val snackbar = remember { SnackbarHostState() }
    if (isRecipeSaved) {
        val text = stringResource(R.string.recipe_saved)
        val open = stringResource(R.string.recipe_open)
        LaunchedEffect(snackbar) {
            val result = snackbar.showSnackbar(text, open, duration = SnackbarDuration.Long)
            if (result == SnackbarResult.ActionPerformed) onOpenRecipe() else onRecipeSeen()
        }
    }
    Scaffold(bottomBar = bottomBar, snackbarHost = { SnackbarHost(snackbar) }) { padding ->
        // Composed with its cards only: an empty column would forget how far it was scrolled.
        val (shownDay, log) = loaded?.value ?: return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            MainHeader(stringResource(R.string.food)) {
                DayPicker(day, today, onPick = { picked = it.takeIf { day -> day < today } })
            }
            val onPlate = log.onPlate.toInt()
            CardsBelow(listOf(onPlate > 0, log.doubt)) {
                // Another day is just there: nothing moves from one to the other.
                key(shownDay) {
                    Column {
                        Appearing(onPlate.takeIf { it > 0 }, below = Space.gap) {
                            PlateNote(it, onOpenPlate)
                        }
                        Appearing(log.doubt, below = Space.gap, id = { it.day }) {
                            DoubtCard(core, it, today, onOpen = { picked = it.day })
                        }
                        DayTotalsCard(
                            log,
                            showsAll,
                            onShowAll = { showsAll = it },
                            onOpenTargets,
                            onOpenTraining = { onOpenTraining(shownDay) },
                        )
                    }
                    log.meals.forEach { meal ->
                        MealCard(
                            meal,
                            isToday = shownDay == today,
                            onAdd = { onAdd(shownDay, meal.meal) },
                            onRepeat = { onRepeat(shownDay, meal.meal) },
                            onOpen = { onOpen(it.id, shownDay) },
                            onSaveAsRecipe = { onSaveAsRecipe(shownDay, meal.meal) },
                        )
                    }
                    if (log.hasGoal && shownDay < today) MarkCard(core, log, shownDay, today)
                }
            }
        }
    }
}

/** The name of another day leads back to today. */
@Composable
private fun DayPicker(day: LocalDate, today: LocalDate, onPick: (LocalDate) -> Unit) {
    RoundButton(
        R.drawable.ic_chevron_left,
        stringResource(R.string.food_previous_day),
        onClick = { onPick(day.minusDays(1)) },
    )
    if (day == today) {
        Text(stringResource(R.string.tab_today), style = MaterialTheme.typography.labelLarge)
    } else {
        TextButton({ onPick(today) }, contentPadding = PaddingValues()) {
            Text(day.shortWithWeekday(), style = MaterialTheme.typography.labelLarge)
        }
    }
    RoundButton(
        R.drawable.ic_chevron_right,
        stringResource(R.string.food_next_day),
        onClick = { onPick(day.plusDays(1)) },
        enabled = day < today,
    )
}

@Composable
private fun MealCard(
    log: MealLog,
    isToday: Boolean,
    onAdd: () -> Unit,
    onRepeat: () -> Unit,
    onOpen: (FoodEntry) -> Unit,
    onSaveAsRecipe: () -> Unit,
) {
    val name = stringResource(log.meal.label)
    val isEmpty = log.entries.isEmpty()
    // An empty meal is only a row, so that all four fit below the totals.
    HuginCard(contentPadding = PaddingValues(horizontal = Space.card)) {
        Column {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    painterResource(log.meal.icon),
                    contentDescription = null,
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
                StartAndEnd(
                    Modifier.weight(1f),
                    end = {
                        if (log.canRepeat) {
                            TextButton(
                                onRepeat,
                                contentPadding = PaddingValues(horizontal = Space.gap),
                            ) {
                                Text(
                                    stringResource(
                                        if (isToday) R.string.meal_repeat_yesterday
                                        else R.string.meal_repeat_day_before
                                    )
                                )
                            }
                        }
                        if (!isEmpty) {
                            Text(
                                stringResource(R.string.food_kcal, log.kcal),
                                Modifier.padding(horizontal = Space.gap),
                                color = Palette.muted,
                                style = MaterialTheme.typography.bodyMedium,
                            )
                        }
                        if (log.makesRecipe) MealMenu(name, onSaveAsRecipe)
                        IconButton(
                            onAdd,
                            // The plus lines up with the numbers, not its touch target.
                            Modifier.offset(x = (Space.touchTarget - IconSize.large) / 2)
                                .size(Space.touchTarget),
                        ) {
                            Icon(
                                painterResource(R.drawable.ic_plus),
                                stringResource(R.string.food_add_to, name),
                                Modifier.size(IconSize.large),
                                tint = Palette.accent,
                            )
                        }
                    },
                ) {
                    Text(name, style = MaterialTheme.typography.titleMedium)
                }
            }
            Column {
                Appearing(
                    log.shares.takeIf { !isEmpty },
                    above = Space.tight,
                    below = Space.tight,
                ) {
                    MacroBar(it)
                }
                MovingRows(log.entries, { it.id }) { entry ->
                    EntryRow(entry, onClick = { onOpen(entry) })
                }
                // The room below the last entry.
                Appearing(!isEmpty, above = Space.gap) {}
            }
        }
    }
}

@Composable
private fun MealMenu(meal: String, onSaveAsRecipe: () -> Unit) {
    var isOpen by remember { mutableStateOf(false) }
    Box {
        IconButton({ isOpen = true }, Modifier.size(Space.touchTarget)) {
            Icon(
                painterResource(R.drawable.ic_more),
                stringResource(R.string.meal_more, meal),
                Modifier.size(IconSize.large),
                tint = Palette.muted,
            )
        }
        DropdownMenu(isOpen, { isOpen = false }) {
            MenuItem(R.drawable.ic_recipe, stringResource(R.string.recipe_save_meal)) {
                isOpen = false
                onSaveAsRecipe()
            }
        }
    }
}

/** A food in a meal or on the plate. */
@Composable
fun EntryRow(entry: FoodEntry, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .clickable(onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(entry.name, style = MaterialTheme.typography.bodyLarge)
            val amount = LocalResources.current.amount(entry.food, entry.base, entry.amount)
            Text(
                if (entry.isRecipe) stringResource(R.string.recipe_entry, amount) else amount,
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        Text(
            stringResource(R.string.food_kcal_number, entry.kcal),
            style = MaterialTheme.typography.labelLarge,
        )
    }
}
