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
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.Food
import de.hugin.bridge.FoodAmount
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodPortion
import de.hugin.bridge.FoodValues
import de.hugin.bridge.Ingredient
import de.hugin.bridge.amountValues

/** The ingredients of a recipe or an entry while they are changed. */
class IngredientsInput
private constructor(list: List<Ingredient>, isPicking: Boolean, edited: Int?) {
    constructor(list: List<Ingredient>) : this(list, false, null)

    var list by mutableStateOf(list)

    /** Whether a food is searched to be added. */
    var isPicking by mutableStateOf(isPicking)

    /** The place of the one in the sheet. */
    var edited by mutableStateOf(edited)

    companion object {
        val Saver =
            listSaver<IngredientsInput, Any?>(
                save = { listOf(it.isPicking, it.edited, ArrayList(it.list.map(::saved))) },
                restore = { (isPicking, edited, list) ->
                    val ingredients = (list as List<*>).map { restored(it as List<*>) }
                    IngredientsInput(ingredients, isPicking as Boolean, edited as Int?)
                },
            )

        private fun saved(ingredient: Ingredient): ArrayList<Any?> {
            val (food, amount) = ingredient
            val values = food.values
            return arrayListOf(
                food.id,
                food.isOwn,
                food.isProduct,
                food.isRecipe,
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

        private fun restored(saved: List<*>): Ingredient {
            val next = saved.iterator()
            return Ingredient(
                Food(
                    id = next.next() as String,
                    isOwn = next.next() as Boolean,
                    isProduct = next.next() as Boolean,
                    isRecipe = next.next() as Boolean,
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
                    portion =
                        (next.next() as String?)?.let { FoodPortion(it, next.next() as Double) },
                ),
            )
        }
    }
}

/** Starts from [list], whatever it is later. */
@Composable
fun rememberIngredientsInput(list: List<Ingredient>): IngredientsInput =
    rememberSaveable(saver = IngredientsInput.Saver) { IngredientsInput(list) }

/**
 * The screen [content] with an [IngredientsCard], or the search for a food to add in its place.
 * What [content] has to keep meanwhile is remembered outside of it.
 */
@Composable
fun IngredientsEditor(
    core: Core,
    finder: ProductFinder,
    labels: LabelReader,
    input: IngredientsInput,
    content: @Composable () -> Unit,
) {
    if (input.isPicking) {
        IngredientPicker(
            core,
            finder,
            labels,
            onPicked = {
                input.list += it
                input.isPicking = false
            },
            onClose = { input.isPicking = false },
        )
        return
    }
    content()
    val edited = input.edited ?: return
    // The sheet gets Back itself only once its window is up.
    BackHandler { input.edited = null }
    IngredientSheet(
        core,
        input.list[edited],
        onChange = { new ->
            input.list = input.list.mapIndexed { at, old -> if (at == edited) new else old }
        },
        onRemove = {
            input.edited = null
            input.list = input.list.filterIndexed { at, _ -> at != edited }
        },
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
                stringResource(R.string.ingredients),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
            if (input.list.isNotEmpty()) MacroLegend()
        }
        if (input.list.isEmpty()) {
            Text(
                about,
                color = Palette.muted,
                style = MaterialTheme.typography.titleSmall,
            )
        }
        Column {
            input.list.forEachIndexed { at, ingredient ->
                IngredientRow(ingredient) { input.edited = at }
            }
        }
        TextButton({ input.isPicking = true }, contentPadding = PaddingValues()) {
            Icon(
                painterResource(R.drawable.ic_plus),
                contentDescription = null,
                Modifier.padding(end = Space.tight).size(IconSize.small),
            )
            Text(stringResource(R.string.ingredient_add))
        }
    }
}

@Composable
private fun IngredientRow(ingredient: Ingredient, onClick: () -> Unit) {
    val (food, amount) = ingredient
    val holds = remember(ingredient) { amountValues(food, amount) }
    Row(
        Modifier.fillMaxWidth()
            .clickable(onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(food.name, style = MaterialTheme.typography.bodyLarge)
            Text(
                LocalResources.current.amount(food.id, food.base, amount),
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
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
}
