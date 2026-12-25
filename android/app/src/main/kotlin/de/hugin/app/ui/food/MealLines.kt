package de.hugin.app.ui.food

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.IconAndTextButton
import de.hugin.app.ui.components.MenuItem
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.plan.inside
import de.hugin.app.ui.targets.RowsPadding
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodEntry
import de.hugin.bridge.Meal
import de.hugin.bridge.MealLine

/** What a tap in the [MealLines] does. */
class MealActions(
    val onAdd: (Meal) -> Unit,
    val onOpen: (FoodEntry) -> Unit,
    val onMove: (MealLine, name: String, foods: String) -> Unit,
    val onSaveAsRecipe: (Meal) -> Unit,
    val onDelete: (Meal) -> Unit,
)

/** The meals of a day as rows: those with food unfold, the empty ones have a plus. */
@Composable
fun MealLines(lines: List<MealLine>, actions: MealActions) {
    if (lines.isEmpty()) return
    // The one that was logged to last is open, and the others close when that is another one.
    val last = lines.find { it.isUnfolded }?.meal
    HuginCard(contentPadding = RowsPadding) {
        lines.forEachIndexed { index, line ->
            key(line.meal.name) {
                Column {
                    if (index > 0) HorizontalDivider(color = Palette.track)
                    if (line.entries.isEmpty()) EmptyLine(line.meal) { actions.onAdd(line.meal) }
                    else FilledLine(line, "$last", actions)
                }
            }
        }
    }
}

@Composable
private fun EmptyLine(meal: Meal, onAdd: () -> Unit) {
    val name = stringResource(meal.label)
    Row(
        Modifier.fillMaxWidth()
            .clickable(
                onClickLabel = stringResource(R.string.food_add_to, name),
                role = Role.Button,
                onClick = onAdd,
            )
            .heightIn(min = Space.addButton),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        MealIcon(meal)
        Text(
            name,
            Modifier.weight(1f),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyLarge,
        )
        Icon(
            painterResource(R.drawable.ic_plus),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = Palette.accent,
        )
    }
}

@Composable
private fun MealIcon(meal: Meal) {
    Icon(
        painterResource(meal.icon),
        contentDescription = null,
        Modifier.size(IconSize.small),
        tint = Palette.muted,
    )
}

@Composable
private fun FilledLine(line: MealLine, last: String, actions: MealActions) {
    var isOpen by rememberSaveable(last) { mutableStateOf(line.isUnfolded) }
    val name = stringResource(line.meal.label)
    Row(
        Modifier.fillMaxWidth()
            .folds(isOpen) { isOpen = !isOpen }
            .heightIn(min = Space.addButton)
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        MealIcon(line.meal)
        Column(Modifier.weight(1f)) {
            Text(name, style = MaterialTheme.typography.bodyLarge)
            Column { Appearing(!isOpen) { Caption(line.names.text()) } }
        }
        Text(
            stringResource(R.string.food_kcal_number, line.kcal),
            style = MaterialTheme.typography.labelLarge,
        )
        FoldArrow(isOpen)
    }
    Appearing(isOpen) {
        Column(Modifier.padding(start = IconSize.small + Space.gap, bottom = Space.gap)) {
            MovingRows(line.entries, { it.id }) { entry ->
                EntryRow(entry, onClick = { actions.onOpen(entry) })
            }
            MealButtons(line, name, actions)
        }
    }
}

@Composable
private fun MealButtons(line: MealLine, name: String, actions: MealActions) {
    val inside = name.inside()
    val foods = line.names.text()
    var isMenuOpen by remember { mutableStateOf(false) }
    // One that lacks room for its word goes below.
    FlowRow(
        Modifier.padding(top = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        IconAndTextButton(
            R.drawable.ic_plus,
            stringResource(R.string.food),
            { actions.onAdd(line.meal) },
            Modifier.weight(1f),
        )
        IconAndTextButton(
            R.drawable.ic_arrow_right,
            stringResource(R.string.move),
            { actions.onMove(line, inside, foods) },
            Modifier.weight(1f),
        )
        Box {
            IconAndTextButton(
                R.drawable.ic_more,
                stringResource(R.string.meal_more, name),
                { isMenuOpen = true },
                isTextShown = false,
            )
            DropdownMenu(isMenuOpen, { isMenuOpen = false }) {
                if (line.makesRecipe) {
                    MenuItem(R.drawable.ic_recipe, stringResource(R.string.recipe_save_meal)) {
                        isMenuOpen = false
                        actions.onSaveAsRecipe(line.meal)
                    }
                }
                MenuItem(R.drawable.ic_delete, stringResource(R.string.meal_delete)) {
                    isMenuOpen = false
                    actions.onDelete(line.meal)
                }
            }
        }
    }
}

/** A food in a meal. */
@Composable
private fun EntryRow(entry: FoodEntry, onClick: () -> Unit) {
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
            Caption(
                if (entry.isEstimate) {
                    stringResource(
                        R.string.food_meal_and_amount,
                        amount,
                        stringResource(R.string.food_source_estimate),
                    )
                } else amount
            )
        }
        Text(
            stringResource(R.string.food_kcal_number, entry.kcal),
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

/** A row or card that shows more or less with a tap. */
@Composable
fun Modifier.folds(isOpen: Boolean, onToggle: () -> Unit): Modifier {
    val state = stringResource(if (isOpen) R.string.unfolded else R.string.folded)
    return clickable(role = Role.Button, onClick = onToggle).semantics { stateDescription = state }
}

@Composable
fun FoldArrow(isOpen: Boolean) {
    val turn = animateFloatAsState(if (isOpen) 180f else 0f, Motion.change(), label = "arrow")
    Icon(
        painterResource(R.drawable.ic_chevron_down),
        contentDescription = null,
        Modifier.size(IconSize.small).graphicsLayer { rotationZ = turn.value },
        tint = Palette.muted,
    )
}

/** What a tap unfolds below it. */
@Composable
fun FoldRow(text: String, isOpen: Boolean, onToggle: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().folds(isOpen, onToggle).heightIn(min = Space.touchTarget),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text,
            Modifier.weight(1f),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
        FoldArrow(isOpen)
    }
}
