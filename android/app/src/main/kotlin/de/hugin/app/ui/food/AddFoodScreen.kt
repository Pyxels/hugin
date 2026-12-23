package de.hugin.app.ui.food

import androidx.annotation.DrawableRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.LogMessage
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.cardRow
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.FoundFood
import de.hugin.bridge.Meal
import de.hugin.bridge.mealAt
import java.time.LocalDate
import java.time.LocalDateTime

/** The foods found by [text]. */
private class Results(val text: String, val foods: List<FoundFood>)

/**
 * Finds a food to log. Plus logs its last amount; the row, or Plus on a food without one, opens the
 * amount sheet with [onOpen]. Stays open for the next food. Without an [initialMeal], day and meal
 * follow the clock until one is picked.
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
    onNewFood: (MealOnDay) -> Unit,
) {
    val today = now.toLocalDate()
    var picked by rememberSaveable { mutableStateOf(initialMeal) }
    val meal = picked ?: MealOnDay(today, mealAt(now.toLocalTime()))
    var text by rememberSaveable { mutableStateOf("") }
    val results = core.query(text) { Results(text, it.searchFoods(text)) }?.value
    val focus = LocalFocusManager.current
    val snackbar = remember { SnackbarHostState() }
    Message(logger, snackbar)
    finder.OnFound { onFound(it, meal) }

    fun add(food: FoundFood) {
        val last = food.last
        when {
            logger.isSettling -> {}
            last == null -> onOpen(food.id, meal)
            else ->
                logger.log(food.name, food.base, last) {
                    it.logFood(meal.day, meal.meal, food.id, last, today)
                }
        }
    }
    Scaffold(
        Modifier.imePadding(),
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Column(
                Modifier.padding(Space.screen),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                Header(meal, today, onClose, onMeal = { picked = meal.copy(meal = it) })
                SearchField(text, onChange = { text = it })
            }
            if (results == null) return@Column
            // The results of another text start at the top.
            val list =
                rememberSaveable(results.text, saver = LazyListState.Saver) { LazyListState() }
            LazyColumn(
                state = list,
                contentPadding =
                    PaddingValues(
                        start = Space.screen,
                        end = Space.screen,
                        bottom = Space.screen,
                    ),
            ) {
                item { Ways({ onBarcode(meal) }, { onNewFood(meal) }) }
                val isSearch = results.text.isNotBlank()
                item { if (results.foods.isEmpty()) NoFoods(isSearch) else ListTitle(isSearch) }
                itemsIndexed(results.foods, key = { _, food -> food.id }) { index, food ->
                    FoodRow(
                        food,
                        isLast = index == results.foods.lastIndex,
                        onAdd = { add(food) },
                        onClick = { onOpen(food.id, meal) },
                        Modifier.animateItem(),
                    )
                }
                if (isSearch) {
                    productSearch(
                        finder,
                        results.text,
                        onSearch = {
                            focus.clearFocus()
                            finder.search(results.text)
                        },
                    )
                }
            }
        }
    }
}

/** Shows what the [logger] has to say, with Undo after a log. */
@Composable
private fun Message(logger: FoodLogger, snackbar: SnackbarHostState) {
    val message = logger.message ?: return
    val resources = LocalResources.current
    val text =
        when (message) {
            is LogMessage.Logged ->
                stringResource(
                    R.string.food_logged,
                    message.name,
                    resources.amount(message.base, message.amount),
                )
            is LogMessage.Refused -> message.error.text()
        }
    val undo = stringResource(R.string.food_undo).takeIf { message is LogMessage.Logged }
    LaunchedEffect(message) {
        val result = snackbar.showSnackbar(text, undo, duration = SnackbarDuration.Long)
        if (result == SnackbarResult.ActionPerformed && message is LogMessage.Logged) {
            logger.undo(message)
        } else {
            logger.clear(message)
        }
    }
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

@Composable
private fun SearchField(text: String, onChange: (String) -> Unit) {
    val focus = LocalFocusManager.current
    Surface(shape = CircleShape, color = Palette.surface, shadowElevation = Space.lift) {
        TextField(
            text,
            onChange,
            Modifier.fillMaxWidth(),
            textStyle = MaterialTheme.typography.bodyLarge,
            placeholder = {
                Text(
                    stringResource(R.string.food_search),
                    style = MaterialTheme.typography.bodyLarge,
                )
            },
            leadingIcon = {
                Icon(
                    painterResource(R.drawable.ic_search),
                    contentDescription = null,
                    Modifier.size(IconSize.large),
                )
            },
            trailingIcon = {
                if (text.isNotEmpty()) {
                    IconButton({ onChange("") }) {
                        Icon(
                            painterResource(R.drawable.ic_close),
                            stringResource(R.string.food_search_clear),
                            Modifier.size(IconSize.small),
                        )
                    }
                }
            },
            singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions { focus.clearFocus() },
            colors =
                TextFieldDefaults.colors(
                    focusedContainerColor = Palette.surface,
                    unfocusedContainerColor = Palette.surface,
                    focusedIndicatorColor = Color.Transparent,
                    unfocusedIndicatorColor = Color.Transparent,
                ),
        )
    }
}

/** The other ways to a food than the search. */
@Composable
private fun Ways(onBarcode: () -> Unit, onOwnFood: () -> Unit) {
    Row(
        Modifier.padding(bottom = Space.gap).height(IntrinsicSize.Min),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        Way(R.drawable.ic_barcode, stringResource(R.string.barcode), onBarcode)
        Way(R.drawable.ic_own_food, stringResource(R.string.food_own), onOwnFood)
    }
}

@Composable
private fun RowScope.Way(@DrawableRes icon: Int, text: String, onClick: () -> Unit) {
    HuginCard(Modifier.weight(1f).fillMaxHeight(), onClick, PaddingValues(Space.gap)) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.align(Alignment.CenterHorizontally).size(IconSize.circleSmall),
            tint = Palette.accent,
        )
        Text(
            text,
            Modifier.align(Alignment.CenterHorizontally),
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

@Composable
private fun NoFoods(isSearch: Boolean) {
    HuginCard {
        Text(
            stringResource(if (isSearch) R.string.food_none_found else R.string.food_none_recent),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyLarge,
        )
    }
}

@Composable
private fun ListTitle(isSearch: Boolean) {
    Row(
        Modifier.fillMaxWidth()
            .cardRow(isFirst = true, isLast = false)
            .padding(start = Space.card, top = Space.card, end = Space.card),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            stringResource(if (isSearch) R.string.food_results else R.string.food_recent),
            Modifier.weight(1f),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
        MacroLegend()
    }
}

@Composable
private fun FoodRow(
    food: FoundFood,
    isLast: Boolean,
    onAdd: () -> Unit,
    onClick: () -> Unit,
    modifier: Modifier,
) {
    Row(
        modifier
            .fillMaxWidth()
            .cardRow(isFirst = false, isLast)
            .clickable(onClick = onClick)
            .padding(horizontal = Space.card, vertical = Space.tight)
            .padding(bottom = if (isLast) Space.tight else 0.dp),
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(food.name, style = MaterialTheme.typography.bodyLarge)
            Text(
                food.source(),
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
            MacroBar(
                food.shares,
                Modifier.padding(top = Space.tight).width(ChartMark.barSmallWidth),
                ChartMark.barSmall,
            )
        }
        Text(
            stringResource(R.string.food_kcal, food.kcal),
            style = MaterialTheme.typography.labelLarge,
        )
        IconButton(
            onAdd,
            // The plus lines up with the edge of the card, not its touch target.
            Modifier.offset(x = (Space.touchTarget - IconSize.circle) / 2).size(Space.touchTarget),
        ) {
            Icon(
                painterResource(R.drawable.ic_plus_circle),
                stringResource(R.string.food_log_one, food.name),
                Modifier.size(IconSize.circle),
                tint = Palette.accent,
            )
        }
    }
}

/** BLS · per 100 g · last 60 g. The last amount is what Plus logs. */
@Composable
private fun FoundFood.source(): String {
    val from =
        stringResource(
            when {
                isOwn -> R.string.food_own
                isProduct -> R.string.food_source_products
                else -> R.string.food_source_bls
            }
        )
    val per = stringResource(if (base == FoodBase.PORTION) base.unit else base.label)
    val last = last ?: return stringResource(R.string.food_source, from, per)
    return stringResource(
        R.string.food_source_last,
        from,
        per,
        LocalResources.current.amount(base, last),
    )
}
