package de.hugin.app.ui.food

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.LabelReader
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.components.ScreenOver
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.DescribedFood
import de.hugin.bridge.Food
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.FoodValues
import de.hugin.bridge.Ingredient
import de.hugin.bridge.amountValues

/** An [ingredient], or a food of a meal with what Claude [estimate]d for it. */
data class ListedFood(
    val ingredient: Ingredient,
    val estimate: Ingredient? = null,
    private val isEstimateDoubtful: Boolean = false,
) {
    constructor(food: DescribedFood) : this(food.ingredient, food.estimate, food.isDoubtful)

    /** Whether it has other values than the estimate. */
    val isMatched
        get() = estimate != null && ingredient.food.id != estimate.food.id

    /** Whether the kcal and the macros of the food contradict each other. */
    val isDoubtful
        get() = isEstimateDoubtful && !isMatched

    fun saved(): ArrayList<Any?> =
        arrayListOf(ingredient.saved(), estimate?.saved(), isEstimateDoubtful)

    companion object {
        fun restored(saved: List<*>): ListedFood {
            val (ingredient, estimate, isDoubtful) = saved
            return ListedFood(
                restoredIngredient(ingredient as List<*>),
                (estimate as List<*>?)?.let(::restoredIngredient),
                isDoubtful as Boolean,
            )
        }
    }
}

/**
 * The ingredients of a recipe or an entry while they are changed, or the foods of a meal that
 * Claude described ([isMeal]).
 */
class IngredientsInput
private constructor(
    val isMeal: Boolean,
    foods: List<ListedFood>,
    isPicking: Boolean,
    swapped: Int?,
    edited: Int?,
) {
    constructor(
        list: List<Ingredient>,
        isMeal: Boolean,
    ) : this(isMeal, list.map { ListedFood(it) }, false, null, null)

    var foods by mutableStateOf(foods)

    val list: List<Ingredient>
        get() = foods.map { it.ingredient }

    /** Whether a food is searched, to be added or to take the place of the [swapped] one. */
    var isPicking by mutableStateOf(isPicking)
        private set

    var swapped by mutableStateOf(swapped)
        private set

    /** The place of the one in the sheet. */
    var edited by mutableStateOf(edited)

    /** Searches a food to add, or one for the place [swapped]. */
    fun pick(swapped: Int? = null) {
        this.swapped = swapped
        edited = null
        isPicking = true
    }

    fun stopPicking() {
        isPicking = false
        swapped = null
    }

    fun onPicked(new: Ingredient) {
        val at = swapped
        if (at == null) foods += ListedFood(new) else set(at, new)
        stopPicking()
    }

    operator fun set(at: Int, new: Ingredient) {
        foods = foods.mapIndexed { i, old -> if (i == at) old.copy(ingredient = new) else old }
    }

    fun remove(at: Int) {
        edited = null
        foods = foods.filterIndexed { i, _ -> i != at }
    }

    companion object {
        val Saver =
            listSaver<IngredientsInput, Any?>(
                save = {
                    val foods = ArrayList(it.foods.map(ListedFood::saved))
                    listOf(it.isMeal, it.isPicking, it.swapped, it.edited, foods)
                },
                restore = { (isMeal, isPicking, swapped, edited, foods) ->
                    IngredientsInput(
                        isMeal as Boolean,
                        (foods as List<*>).map { ListedFood.restored(it as List<*>) },
                        isPicking as Boolean,
                        swapped as Int?,
                        edited as Int?,
                    )
                },
            )
    }
}

private fun Ingredient.saved(): ArrayList<Any?> {
    val values = food.values
    return arrayListOf(
        food.id,
        food.isOwn,
        food.isProduct,
        food.isRecipe,
        food.isEstimate,
        food.name,
        food.base.name,
        values.kcal,
        values.protein,
        values.carbs,
        values.fat,
        values.fibre,
        values.sugar,
        values.salt,
        amount.quantity,
        amount.portion?.name,
        amount.portion?.size,
    )
}

private fun restoredIngredient(saved: List<*>): Ingredient {
    val next = saved.iterator()
    return Ingredient(
        Food(
            id = next.next() as String,
            isOwn = next.next() as Boolean,
            isProduct = next.next() as Boolean,
            isRecipe = next.next() as Boolean,
            isEstimate = next.next() as Boolean,
            name = next.next() as String,
            base = FoodBase.valueOf(next.next() as String),
            values =
                FoodValues(
                    kcal = next.next() as Double,
                    protein = next.next() as Double,
                    carbs = next.next() as Double,
                    fat = next.next() as Double,
                    fibre = next.next() as Double?,
                    sugar = next.next() as Double?,
                    salt = next.next() as Double?,
                ),
        ),
        FoodAmount(
            quantity = next.next() as Double,
            portion = (next.next() as String?)?.let { FoodPortion(it, next.next() as Double) },
        ),
    )
}

/** Starts from [list], whatever it is later. */
@Composable
fun rememberIngredientsInput(
    list: List<Ingredient>,
    isMeal: Boolean = false,
): IngredientsInput =
    rememberSaveable(saver = IngredientsInput.Saver) { IngredientsInput(list, isMeal) }

/**
 * The screen [content] with an [IngredientsCard], or the search for a food to add in its place.
 * What [content] has to keep meanwhile is remembered outside of it. The foods of a meal can also be
 * swapped for others.
 */
@Composable
fun IngredientsEditor(
    core: Core,
    finder: ProductFinder,
    labels: LabelReader,
    input: IngredientsInput,
    content: @Composable () -> Unit,
) {
    ScreenOver(
        input.isPicking,
        onClose = {
            finder.clear()
            input.stopPicking()
        },
        screen = {
            IngredientPicker(
                core,
                finder,
                labels,
                input.isMeal,
                swapped = remember { input.swapped?.let { input.list[it] } },
                onPicked = input::onPicked,
                onClose = input::stopPicking,
            )
        },
        content,
    )
    val edited = input.edited ?: return
    // The sheet gets Back itself only once its window is up.
    BackHandler { input.edited = null }
    IngredientSheet(
        core,
        input.foods[edited],
        onChange = { input[edited] = it },
        onSwap =
            if (input.isMeal) {
                {
                    input[edited] = it
                    input.pick(swapped = edited)
                }
            } else null,
        onRemove = { input.remove(edited) },
        onClose = { input.edited = null },
    )
}

/** Lists the ingredients, or says what they are [about]. A tap on one opens its amount. */
@Composable
fun IngredientsCard(input: IngredientsInput, about: String) {
    HuginCard(
        contentPadding =
            PaddingValues(
                start = Space.card,
                top = Space.card,
                end = Space.card,
                bottom = Space.tight,
            )
    ) {
        FlowRow(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                stringResource(if (input.isMeal) R.string.describe_foods else R.string.ingredients),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
            if (input.list.isNotEmpty()) MacroLegend()
        }
        Column {
            Appearing(about.takeIf { input.list.isEmpty() }, below = Space.tight) {
                Text(
                    it,
                    color = Palette.muted,
                    style = MaterialTheme.typography.titleSmall,
                )
            }
            val ids = input.foods.map { it.ingredient.food.id }
            MovingRows(
                input.foods.withIndex().toList(),
                // The same food can be there twice.
                { (at, _) -> ids[at] to ids.take(at).count { it == ids[at] } },
            ) { (at, food) ->
                IngredientRow(food, input.isMeal) { input.edited = at }
            }
        }
        TextButton({ input.pick() }, contentPadding = PaddingValues()) {
            Icon(
                painterResource(R.drawable.ic_plus),
                contentDescription = null,
                Modifier.padding(end = Space.tight).size(IconSize.small),
            )
            Text(
                stringResource(if (input.isMeal) R.string.describe_add else R.string.ingredient_add)
            )
        }
    }
}

@Composable
private fun IngredientRow(listed: ListedFood, isMeal: Boolean, onClick: () -> Unit) {
    val ingredient = listed.ingredient
    val (food, amount) = ingredient
    val text = LocalResources.current.amount(food.id, food.base, amount)
    val holds = remember(ingredient) { amountValues(food, amount) }
    Column(
        Modifier.fillMaxWidth()
            .clickable(onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight),
        verticalArrangement = Arrangement.spacedBy(Space.tight, Alignment.CenterVertically),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(food.name, style = MaterialTheme.typography.bodyLarge)
                Text(
                    if (isMeal)
                        stringResource(R.string.food_meal_and_amount, text, food.sourceText())
                    else text,
                    color = Palette.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
                listed.estimate
                    ?.takeIf { listed.isMatched && it.food.name != food.name }
                    ?.let {
                        Text(
                            stringResource(R.string.describe_called, it.food.name),
                            color = Palette.muted,
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                MacroBar(
                    holds.shares,
                    Modifier.padding(top = Space.tight).width(ChartMark.barSmallWidth),
                    ChartMark.barSmall,
                )
            }
            Text(
                stringResource(R.string.food_kcal, holds.values.kcal),
                style = MaterialTheme.typography.labelLarge,
            )
        }
        if (listed.isDoubtful) Doubt(stringResource(R.string.describe_doubtful))
    }
}
