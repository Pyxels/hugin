package de.hugin.app.ui.food

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.LogMessage
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.Undoable
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.cardRow
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoundFood
import de.hugin.bridge.Hugin
import de.hugin.bridge.LastAmount
import java.time.LocalDate

/** The foods found by [text]. */
private class Results(val text: String, val foods: List<FoundFood>)

/** In the order of [ids]; what is not among them joins at the end, so no food moves once shown. */
private fun List<FoundFood>.inOrder(ids: MutableList<String>): List<FoundFood> {
    ids += map { it.id } - ids.toSet()
    return sortedBy { ids.indexOf(it.id) }
}

/**
 * Lists what [search] finds on the phone, then at Open Food Facts. A food opens with [onOpen]; Plus
 * is only there with [onAdd].
 */
@Composable
fun FoodSearch(
    core: Core,
    finder: ProductFinder,
    search: (Hugin, String) -> List<FoundFood>,
    onAdd: ((FoundFood) -> Unit)?,
    onOpen: (FoundFood) -> Unit,
    ways: List<Way>,
    snackbarHost: @Composable () -> Unit = {},
    header: @Composable () -> Unit,
) {
    var text by rememberSaveable { mutableStateOf("") }
    val results = core.query(text) { Results(text, search(it, text)) }?.value
    val focus = LocalFocusManager.current
    Scaffold(Modifier.imePadding(), snackbarHost = snackbarHost) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Column(
                Modifier.padding(Space.screen),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                header()
                SearchField(text, onChange = { text = it })
            }
            if (results == null) return@Column
            // The results of another text start at the top.
            val list =
                rememberSaveable(results.text, saver = LazyListState.Saver) { LazyListState() }
            val order = rememberSaveable(results.text) { ArrayList<String>() }
            val foods = remember(results) { results.foods.inOrder(order) }
            LazyColumn(
                state = list,
                contentPadding =
                    PaddingValues(
                        start = Space.screen,
                        end = Space.screen,
                        bottom = Space.screen,
                    ),
            ) {
                item { Ways(ways, missing = if (foods.isEmpty()) results.text.trim() else "") }
                val isSearch = results.text.isNotBlank()
                item {
                    if (foods.isEmpty()) {
                        NoFoods(
                            stringResource(
                                if (isSearch) R.string.food_none_found
                                else R.string.food_none_recent
                            )
                        )
                    } else {
                        ListTitle(
                            stringResource(
                                if (isSearch) R.string.food_results else R.string.food_recent
                            )
                        )
                    }
                }
                itemsIndexed(foods, key = { _, food -> food.id }) { index, food ->
                    FoodRow(
                        food,
                        isLast = index == foods.lastIndex,
                        onAdd = onAdd?.let { { it(food) } },
                        onClick = { onOpen(food) },
                        Modifier.movingRow(this),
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

/** What Plus does: logs the last amount of [food], or lets [onAsk] ask for one. */
fun FoodLogger.add(food: FoundFood, meal: MealOnDay, today: LocalDate, onAsk: () -> Unit) {
    val last = food.last?.amount
    when {
        isSettling -> {}
        last == null -> onAsk()
        else ->
            log(food.id, food.name, food.base, last) {
                it.logFood(meal.day, meal.meal, food.id, last, today)
            }
    }
}

/** Shows what the [logger] has to say, with Undo after a log. */
@Composable
fun LogMessages(logger: FoodLogger, snackbar: SnackbarHostState) {
    val message = logger.message ?: return
    val resources = LocalResources.current
    val text =
        when (message) {
            is LogMessage.Logged ->
                stringResource(
                    if (message.updatedRecipe) R.string.adjust_logged_and_updated
                    else R.string.food_logged,
                    message.name,
                    resources.amount(message.food, message.base, message.amount),
                )
            is LogMessage.LoggedMeal ->
                pluralStringResource(
                    R.plurals.describe_logged,
                    message.entryIds.size,
                    message.entryIds.size,
                    stringResource(message.meal.label),
                )
            is LogMessage.Refused -> message.error.text()
        }
    val undo =
        when {
            message !is Undoable -> null
            // Undo leaves the recipe as it is now.
            message is LogMessage.Logged && message.updatedRecipe ->
                stringResource(R.string.adjust_undo)
            else -> stringResource(R.string.undo)
        }
    LaunchedEffect(message) {
        val result = snackbar.showSnackbar(text, undo, duration = SnackbarDuration.Long)
        if (result == SnackbarResult.ActionPerformed && message is Undoable) logger.undo(message)
        else logger.clear(message)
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

/** Another way to a food than the search. */
class Way(
    @param:DrawableRes val icon: Int,
    @param:StringRes val text: Int,
    /** Gets what was searched and not found, else an empty text. */
    val onClick: (missing: String) -> Unit,
)

/** The least width of the screen for each way in a row, in dp at normal font size. */
private const val WAY_WIDTH = 90

@Composable
private fun Ways(ways: List<Way>, missing: String) {
    val density = LocalDensity.current
    val width = LocalWindowInfo.current.containerSize.width / density.density / density.fontScale
    val perRow = if (width < WAY_WIDTH * ways.size) 2 else ways.size
    Column(
        Modifier.padding(bottom = Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        ways.chunked(perRow).forEach { row ->
            Row(
                Modifier.height(IntrinsicSize.Min),
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                row.forEach { WayCard(it, onClick = { it.onClick(missing) }) }
            }
        }
    }
}

@Composable
private fun RowScope.WayCard(way: Way, onClick: () -> Unit) {
    HuginCard(
        Modifier.weight(1f).fillMaxHeight(),
        onClick,
        PaddingValues(horizontal = Space.tight, vertical = Space.gap),
    ) {
        Icon(
            painterResource(way.icon),
            contentDescription = null,
            Modifier.align(Alignment.CenterHorizontally).size(IconSize.circleSmall),
            tint = Palette.accent,
        )
        Text(
            stringResource(way.text),
            Modifier.align(Alignment.CenterHorizontally),
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

@Composable
fun NoFoods(text: String) {
    HuginCard {
        Text(
            text,
            color = Palette.muted,
            style = MaterialTheme.typography.bodyLarge,
        )
    }
}

@Composable
fun ListTitle(text: String) {
    FlowRow(
        Modifier.fillMaxWidth()
            .cardRow(isFirst = true, isLast = false)
            .padding(start = Space.card, top = Space.card, end = Space.card),
        horizontalArrangement = Arrangement.SpaceBetween,
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text,
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
        MacroLegend()
    }
}

/**
 * [onAdd] is for the Plus, which is only there with it. The row then shows what that logs, if it
 * does not have to ask.
 */
@Composable
fun FoodRow(
    food: FoundFood,
    isLast: Boolean,
    onAdd: (() -> Unit)?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val last = food.last?.takeIf { onAdd != null }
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
                food.about(last),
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
            stringResource(R.string.food_kcal, last?.kcal ?: food.kcal),
            style = MaterialTheme.typography.labelLarge,
        )
        if (onAdd == null) return@Row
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

/** Where the food is from and what the kcal are for: BLS · last 60 g, else BLS · per 100 g */
@Composable
private fun FoundFood.about(last: LastAmount?): String {
    val from = sourceText(isOwn, isRecipe, isProduct, isEstimate)
    if (last == null) {
        val per = stringResource(if (base == FoodBase.PORTION) base.unit else base.label)
        return stringResource(R.string.food_source, from, per)
    }
    val amount = LocalResources.current.amount(id, base, last.amount)
    return stringResource(R.string.food_source_last, from, amount)
}
