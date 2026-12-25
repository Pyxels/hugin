package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.CardsBelow
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LinkRow
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.dayAndLongMonth
import de.hugin.app.ui.long
import de.hugin.app.ui.targets.DoubtCard
import de.hugin.app.ui.targets.MarkCard
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.titleIn
import de.hugin.app.ui.weight.PaceCard
import de.hugin.bridge.FoodScreen
import de.hugin.bridge.dayAt
import java.time.LocalDate
import java.time.LocalDateTime

/** Where Food leads to. */
class FoodLinks(
    val onAdd: (MealOnDay) -> Unit,
    val onOpen: (entryId: String, LocalDate) -> Unit,
    val onMove: (ToMove) -> Unit,
    val onBarcode: (MealOnDay) -> Unit,
    val onDescribe: (MealOnDay) -> Unit,
    val onOpenPlate: () -> Unit,
    val onOpenWeek: () -> Unit,
    val onLogWeight: () -> Unit,
    val onOpenTraining: (LocalDate) -> Unit,
    val onSaveAsRecipe: (MealOnDay) -> Unit,
)

/**
 * The food of a day: what is left, the meal to log now or the plate, and the other meals. It opens
 * at the [start], null for today. After a meal became a recipe, [isRecipeSaved] until
 * [onRecipeSeen], it offers to open that.
 */
@Composable
fun FoodScreen(
    core: Core,
    logger: FoodLogger,
    now: LocalDateTime,
    start: LocalDate?,
    bottomBar: @Composable () -> Unit,
    links: FoodLinks,
    isRecipeSaved: Boolean,
    onOpenRecipe: () -> Unit,
    onRecipeSeen: () -> Unit,
) {
    val today = dayAt(now)
    // Null is today, also once a new day begins.
    var picked by rememberSaveable { mutableStateOf(start) }
    val day = picked?.takeIf { it < today } ?: today
    val pick = { next: LocalDate -> picked = next.takeIf { it < today } }
    var showsAll by rememberSaveable { mutableStateOf(false) }
    var edit by rememberSaveable { mutableStateOf<PlateEdit?>(null) }
    var deleting by rememberSaveable { mutableStateOf<MealOnDay?>(null) }
    val loaded = core.query(day, now) { day to it.foodScreen(day, dayAt(now), now) }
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
        val (shownDay, food) = loaded?.value ?: return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            Header(day, today, pick)
            CardsBelow(
                listOf(food.doubt, food.isPlateCard, food.plate == null, food.open?.meal, shownDay)
            ) {
                // Another day is just there: nothing moves from one to the other.
                key(shownDay) {
                    FoodOfDay(
                        core,
                        logger,
                        food,
                        shownDay,
                        today,
                        links,
                        showsAll,
                        onShowAll = { showsAll = it },
                        onPick = pick,
                        onEdit = { edit = it },
                        onDelete = { deleting = it },
                    )
                }
            }
        }
    }
    loaded?.value?.let { (_, food) ->
        PlateSheets(core, logger, food.plate, edit, now, onClose = { edit = null })
    }
    deleting?.let { meal ->
        DeleteDialog(
            stringResource(R.string.meal_delete_question, meal.place.text(today)),
            onDelete = { core.send { it.deleteMeal(meal.place) } },
            onClose = { deleting = null },
        )
    }
}

/** On another day than today there is a way back, beside the arrows from day to day. */
@Composable
private fun Header(day: LocalDate, today: LocalDate, onPick: (LocalDate) -> Unit) {
    val isToday = day == today
    MainHeader(
        stringResource(R.string.food),
        if (isToday) stringResource(R.string.food_today, day.dayAndLongMonth())
        else day.titleIn(today),
    ) {
        if (!isToday) {
            TextButton({ onPick(today) }) { Text(stringResource(R.string.tab_today)) }
        }
        RoundButton(
            R.drawable.ic_chevron_left,
            stringResource(R.string.food_previous_day),
            onClick = { onPick(day.minusDays(1)) },
        )
        RoundButton(
            R.drawable.ic_chevron_right,
            stringResource(R.string.food_next_day),
            onClick = { onPick(day.plusDays(1)) },
            enabled = !isToday,
        )
    }
}

@Composable
private fun FoodOfDay(
    core: Core,
    logger: FoodLogger,
    food: FoodScreen,
    day: LocalDate,
    today: LocalDate,
    links: FoodLinks,
    showsAll: Boolean,
    onShowAll: (Boolean) -> Unit,
    onPick: (LocalDate) -> Unit,
    onEdit: (PlateEdit) -> Unit,
    onDelete: (MealOnDay) -> Unit,
) {
    val plate = food.plate?.let { it to food.isPlateCard }
    Column {
        DayTotalsCard(
            food,
            showsAll,
            onShowAll,
            onOpenTraining = { links.onOpenTraining(day) },
            onOpenWeek = links.onOpenWeek,
        )
        // The question stands on its day, the food of today only leads there.
        Appearing(food.doubt, above = Space.gap, id = { it.day }) { doubt ->
            if (doubt.day == day) DoubtCard(core, doubt, today)
            else {
                HuginCard {
                    LinkRow(R.drawable.ic_food, stringResource(R.string.doubt, doubt.day.long())) {
                        onPick(doubt.day)
                    }
                }
            }
        }
        Appearing(plate, above = Space.gap, id = { "${it.second}" }) { (it, isCard) ->
            if (isCard) {
                PlateCard(
                    core,
                    logger,
                    it,
                    today,
                    onEdit,
                    onAddFood = { links.onAdd(MealOnDay(it.place)) },
                )
            } else HuginCard { PlateRow(it, logger, today, links.onOpenPlate) }
        }
        Appearing(food.open, above = Space.gap, id = { it.meal.name }) { open ->
            val place = MealOnDay(day, open.meal)
            OpenMealCard(
                open,
                food.isToday,
                onAdd = { logger.add(it.forPlate(place.place), today) },
                onSearch = { links.onAdd(place) },
                onBarcode = { links.onBarcode(place) },
                onDescribe = { links.onDescribe(place) },
            )
        }
    }
    MealLines(
        food.meals,
        MealActions(
            onAdd = { links.onAdd(MealOnDay(day, it)) },
            onOpen = { links.onOpen(it.id, day) },
            onMove = { line, name, foods ->
                links.onMove(ToMove(MealOnDay(day, line.meal), null, name, foods))
            },
            onSaveAsRecipe = { links.onSaveAsRecipe(MealOnDay(day, it)) },
            onDelete = { onDelete(MealOnDay(day, it)) },
        ),
    )
    if (food.hasGoal && !food.isToday && food.doubt == null) MarkCard(core, food, day, today)
    PaceCard(food.pace, food.hasGoal, links.onOpenWeek, links.onLogWeight)
}
