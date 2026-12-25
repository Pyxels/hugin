package de.hugin.app.ui.food

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.LogMessage
import de.hugin.app.LoggedName
import de.hugin.app.NewOnPlate
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.Undoable
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.cardRow
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.AddToPlate
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodPlace
import de.hugin.bridge.FoundFood
import de.hugin.bridge.Hugin
import de.hugin.bridge.MealOffer
import de.hugin.bridge.PlateView
import kotlinx.coroutines.flow.first

/** What there is to add: meals to eat again, [hasMore] of them when asked, and foods. */
class ToAdd(
    val meals: List<MealOffer>,
    val foods: List<FoundFood>,
    val hasMore: Boolean = false,
)

/** What was found by [text]. */
private class Results(val text: String, val found: ToAdd)

/** How the search shows meals. */
class MealsInSearch(
    val title: String,
    val isToday: Boolean,
    val showsAll: Boolean,
    val onShowAll: (Boolean) -> Unit,
    val onAdd: (MealOffer) -> Unit,
)

/** In the order of [ids]; what is not among them joins at the end, so no food moves once shown. */
private fun List<FoundFood>.inOrder(ids: MutableList<String>): List<FoundFood> {
    ids += map { it.id } - ids.toSet()
    return sortedBy { ids.indexOf(it.id) }
}

/**
 * Below this height, in dp at normal font size and above the keyboard, the list leaves its title
 * out and the bar below it is low. Else a large font leaves no room for a single food.
 */
private const val SHORT_HEIGHT = 320

/**
 * Lists the [start], with a [title] or saying that there are [none], and what [search] finds on the
 * phone for a text [on] a day and meal, then with a [finder] at Open Food Facts. A food stays where
 * it was shown when its place changes, as by logging it, but not in the list of what [isOwn]. A
 * food opens with [onOpen]; Plus is only there with [onAdd]. The [ways] make room for the results
 * of a text; one without any can be the name for [onNewFood]. The rows show what is on the [plate].
 * After each new id in [added] the next food can be typed.
 */
@Composable
fun FoodSearch(
    core: Core,
    finder: ProductFinder?,
    start: ToAdd?,
    search: (Hugin, String) -> ToAdd,
    onAdd: ((FoundFood) -> Unit)?,
    onOpen: (FoundFood) -> Unit,
    onNewFood: (name: String) -> Unit,
    on: MealOnDay? = null,
    meals: MealsInSearch? = null,
    ways: List<Way> = emptyList(),
    title: String? = null,
    @StringRes none: Int = R.string.food_none_recent,
    @StringRes hint: Int = R.string.food_search,
    isOwn: Boolean = false,
    plate: PlateView? = null,
    added: String? = null,
    snackbarHost: @Composable () -> Unit = {},
    bottomBar: @Composable (isShort: Boolean) -> Unit = {},
    header: @Composable () -> Unit,
) {
    var text by rememberSaveable { mutableStateOf("") }
    val found =
        core.query(text, on) { if (text.isBlank()) null else Results(text, search(it, text)) }
    val focus = LocalFocusManager.current
    val field = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    val window = LocalWindowInfo.current
    var seen by rememberSaveable { mutableStateOf(added) }
    LaunchedEffect(added) {
        if (added == null || added == seen) return@LaunchedEffect
        seen = added
        if (text.isEmpty()) return@LaunchedEffect
        text = ""
        // The sheet it was added with closes first.
        snapshotFlow { window.isWindowFocused }.first { it }
        field.requestFocus()
        keyboard?.show()
    }
    BoxWithConstraints(Modifier.imePadding()) {
        val isShort = maxHeight.value / LocalDensity.current.fontScale < SHORT_HEIGHT
        Scaffold(bottomBar = { bottomBar(isShort) }, snackbarHost = snackbarHost) { padding ->
            Column(Modifier.fillMaxSize().padding(padding)) {
                Column(
                    Modifier.padding(Space.screen),
                    verticalArrangement = Arrangement.spacedBy(Space.gap),
                ) {
                    header()
                    SearchField(
                        text,
                        hint,
                        onChange = { text = it },
                        Modifier.focusRequester(field),
                    )
                }
                // The start stays until there are results.
                val results =
                    found?.value?.takeIf { text.isNotBlank() }
                        ?: Results("", start ?: return@Column)
                // The results of another text start at the top.
                val list =
                    rememberSaveable(results.text, saver = LazyListState.Saver) { LazyListState() }
                val order = rememberSaveable(results.text) { ArrayList<String>() }
                val shown = results.found
                val foods =
                    remember(shown, order) {
                        if (isOwn) shown.foods else shown.foods.inOrder(order)
                    }
                LazyColumn(
                    state = list,
                    contentPadding =
                        PaddingValues(
                            start = Space.screen,
                            end = Space.screen,
                            bottom = Space.screen,
                        ),
                ) {
                    val isSearch = results.text.isNotEmpty()
                    if (!isSearch && ways.isNotEmpty()) item("ways") { Ways(ways) }
                    if (meals != null) meals(meals, shown, isSearch, isShort)
                    val hasTitle = !isShort && (isSearch || title != null)
                    if (foods.isNotEmpty() && hasTitle) {
                        item("foods") {
                            ListTitle(
                                title?.takeUnless { isSearch }
                                    ?: stringResource(R.string.food_results)
                            )
                        }
                    }
                    if (foods.isEmpty() && shown.meals.isEmpty()) {
                        item("none") {
                            NoFoods(
                                stringResource(if (isSearch) R.string.food_none_found else none),
                                onNew = { onNewFood(results.text.trim()) }.takeIf { isSearch },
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
                            onPlate = plate.count(food),
                            isFirst = index == 0 && !hasTitle,
                            hasLine = index > 0,
                            isOwn = isOwn,
                        )
                    }
                    if (isSearch && finder != null) {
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
}

private fun LazyListScope.meals(
    meals: MealsInSearch,
    shown: ToAdd,
    isSearch: Boolean,
    isShort: Boolean,
) {
    val offers = shown.meals
    if (offers.isEmpty()) return
    if (!isShort) {
        item("meals") {
            val all: @Composable RowScope.() -> Unit = {
                TextButton({ meals.onShowAll(!meals.showsAll) }) {
                    Text(
                        stringResource(
                            if (meals.showsAll) R.string.offers_fewer else R.string.offers_all
                        )
                    )
                }
            }
            ListTitle(
                if (isSearch) stringResource(R.string.food_meals) else meals.title,
                all.takeIf { !isSearch && shown.hasMore },
            )
        }
    }
    itemsIndexed(offers, key = { _, offer -> "meal ${offer.entries.first()}" }) { index, offer ->
        Column(
            Modifier.movingRow(this)
                .cardRow(isShort && index == 0, index == offers.lastIndex)
                .padding(horizontal = Space.card)
        ) {
            if (index > 0) HorizontalDivider(color = Palette.track)
            OfferRow(offer, meals.isToday, onAdd = { meals.onAdd(offer) })
        }
    }
    item("below meals") { Spacer(Modifier.height(Space.gap)) }
}

/** The food as Plus puts it on the plate for a [place], or null when it has to ask how much. */
fun FoundFood.forPlate(place: FoodPlace): NewOnPlate? {
    val amount = (typed ?: last)?.amount ?: return null
    return NewOnPlate(AddToPlate.Food(id, amount), LoggedName.Food(id, name, base, amount), place)
}

/** How many entries of [food] are on the plate. */
fun PlateView?.count(food: FoundFood): Int =
    this?.foods?.find { it.food == food.id }?.count?.toInt() ?: 0

/**
 * Shows what the [logger] has to say, with Undo. That the plate was logged is not for the screens
 * that close then, unless it is shown over all, [ofLog].
 */
@Composable
fun LogMessages(logger: FoodLogger, snackbar: SnackbarHostState, ofLog: Boolean = false) {
    val message = logger.message?.takeIf { ofLog || it !is LogMessage.Logged } ?: return
    val text =
        when (message) {
            is LogMessage.Added ->
                stringResource(
                    if (message.updatedRecipe) R.string.adjust_added_and_updated
                    else R.string.plate_added,
                    message.name.text(),
                )
            is LogMessage.Changed ->
                stringResource(
                    R.string.plate_changed,
                    message.name.name,
                    LocalResources.current.amount(
                        message.name.id,
                        message.name.base,
                        message.name.amount,
                    ),
                )
            is LogMessage.TakenOff -> stringResource(R.string.plate_taken_off, message.name)
            is LogMessage.Logged ->
                stringResource(R.string.plate_logged, message.place.text(message.today))
            is LogMessage.Moved ->
                stringResource(R.string.meal_moved, message.moved.to.text(message.today))
            is LogMessage.Refused -> message.error.text()
        }
    val undo =
        when {
            message !is Undoable -> null
            // Undo leaves the recipe as it is now.
            message is LogMessage.Added && message.updatedRecipe ->
                stringResource(R.string.adjust_undo)
            else -> stringResource(R.string.undo)
        }
    // What was added can be taken off the plate later too.
    val duration =
        if (message is LogMessage.Added) SnackbarDuration.Short else SnackbarDuration.Long
    LaunchedEffect(message) {
        val result = snackbar.showSnackbar(text, undo, duration = duration)
        if (result == SnackbarResult.ActionPerformed && message is Undoable) logger.undo(message)
        else logger.clear(message)
    }
}

@Composable
private fun SearchField(
    text: String,
    @StringRes hint: Int,
    onChange: (String) -> Unit,
    modifier: Modifier,
) {
    val focus = LocalFocusManager.current
    Surface(shape = CircleShape, color = Palette.surface, shadowElevation = Space.lift) {
        TextField(
            text,
            onChange,
            modifier.fillMaxWidth(),
            textStyle = MaterialTheme.typography.bodyLarge,
            placeholder = {
                Text(
                    stringResource(hint),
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
    /** Why it leads to nothing now. */
    @param:StringRes val about: Int? = null,
    val onClick: () -> Unit,
)

/** The least width of the screen for each way in a row, in dp at normal font size. */
private const val WAY_WIDTH = 90

@Composable
private fun Ways(ways: List<Way>) {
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
                row.forEach { WayCard(it) }
            }
        }
    }
}

@Composable
private fun RowScope.WayCard(way: Way) {
    HuginCard(
        Modifier.weight(1f).fillMaxHeight(),
        way.onClick,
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
        way.about?.let {
            Caption(
                stringResource(it),
                Modifier.align(Alignment.CenterHorizontally),
                TextAlign.Center,
            )
        }
    }
}

@Composable
fun NoFoods(text: String, onNew: (() -> Unit)? = null) {
    HuginCard {
        Text(
            text,
            color = Palette.muted,
            style = MaterialTheme.typography.bodyLarge,
        )
        onNew?.let {
            Button(
                it,
                Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
            ) {
                Text(stringResource(R.string.food_own_new))
            }
        }
    }
}

/** The title of the card of a list, with an [action] at the end. */
@Composable
fun ListTitle(text: String, action: (@Composable RowScope.() -> Unit)? = null) {
    Column(
        Modifier.fillMaxWidth()
            .cardRow(isFirst = true, isLast = false)
            .padding(horizontal = Space.card)
            .padding(top = Space.tight)
    ) {
        Row(
            Modifier.heightIn(min = if (action == null) 0.dp else Space.touchTarget)
                .padding(vertical = if (action == null) Space.tight else 0.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text,
                Modifier.weight(1f).semantics { heading() },
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
            action?.invoke(this)
        }
        HorizontalDivider(color = Palette.track)
    }
}

/**
 * [onAdd] is for the Plus, which is only there with it. The row shows what that adds, if it does
 * not have to ask, and that [onPlate] entries of the food are on the plate. It [isFirst] in a card
 * without a title. In the list of what [isOwn] it says what it is.
 */
@Composable
fun FoodRow(
    food: FoundFood,
    isLast: Boolean,
    onAdd: (() -> Unit)?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onPlate: Int = 0,
    isFirst: Boolean = false,
    hasLine: Boolean = false,
    isOwn: Boolean = false,
) {
    // The plus lines up with the edge of the card, not its touch target.
    val beyond = (Space.touchTarget - IconSize.circle) / 2
    Column(modifier.fillMaxWidth().cardRow(isFirst, isLast)) {
        if (hasLine)
            HorizontalDivider(Modifier.padding(horizontal = Space.card), color = Palette.track)
        Row(
            Modifier.clickable(onClick = onClick)
                .padding(horizontal = Space.card, vertical = Space.tight)
                .padding(
                    top = if (isFirst) Space.tight else 0.dp,
                    bottom = if (isLast) Space.tight else 0.dp,
                ),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val kcal =
                stringResource(R.string.food_kcal, (food.typed ?: food.last)?.kcal ?: food.kcal)
            Column(Modifier.weight(1f)) {
                Text(food.name, style = MaterialTheme.typography.bodyLarge)
                About(food, onPlate, isOwn)
                if (isLargeFont()) Text(kcal, style = MaterialTheme.typography.labelLarge)
            }
            if (!isLargeFont()) {
                Text(
                    kcal,
                    if (onAdd == null) Modifier else Modifier.offset(x = beyond * 2),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
            if (onAdd == null) return@Row
            IconButton(
                onAdd,
                Modifier.offset(x = beyond).size(Space.touchTarget),
            ) {
                Icon(
                    painterResource(
                        if (onPlate > 0) R.drawable.ic_check_circle else R.drawable.ic_plus_circle
                    ),
                    stringResource(R.string.plate_add_one, food.name),
                    Modifier.size(IconSize.circle),
                    tint = Palette.accent,
                )
            }
        }
    }
}

/**
 * On the plate, the amount in the text in bold, and the last one. Where a food is from stands only
 * where it was never logged, or on an estimate.
 */
@Composable
private fun About(food: FoundFood, onPlate: Int, isOwn: Boolean) {
    val resources = LocalResources.current
    val plate =
        if (onPlate == 0) null else pluralStringResource(R.plurals.plate_has, onPlate, onPlate)
    val typed = food.typed?.let { resources.amount(food.id, food.base, it.amount) }
    val last =
        food.last?.let {
            stringResource(
                R.string.food_last,
                resources.amount(food.id, food.base, it.amount),
            )
        }
    val kind =
        when {
            food.isEstimate || (typed == null && last == null && !isOwn) -> food.sourceText()
            isOwn -> stringResource(if (food.isRecipe) R.string.recipe else R.string.food)
            else -> null
        }
    val per =
        if (typed != null || last != null) null
        else {
            stringResource(
                R.string.food_per,
                stringResource(
                    if (food.base == FoodBase.PORTION) food.base.unit else food.base.label
                ),
            )
        }
    val protein =
        food.last?.takeIf { isOwn }?.let { stringResource(R.string.food_grams_protein, it.protein) }
    val dot = stringResource(R.string.food_meal_and_amount, "", "")
    Text(
        buildAnnotatedString {
            listOfNotNull(plate, typed, kind, last, per, protein).forEachIndexed { index, part ->
                if (index > 0) append(dot)
                when (part) {
                    plate -> withStyle(Strong.copy(Palette.accent)) { append(part) }
                    typed -> withStyle(Strong) { append(part) }
                    else -> append(part)
                }
            }
        },
        color = Palette.muted,
        style = MaterialTheme.typography.bodySmall,
    )
}

private val Strong = SpanStyle(Palette.text, fontWeight = FontWeight.ExtraBold)

@Composable
private fun FoundFood.sourceText(): String = sourceText(isOwn, isRecipe, isProduct, isEstimate)
