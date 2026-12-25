package de.hugin.app.ui.food

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodEntry
import de.hugin.bridge.PlateDish
import de.hugin.bridge.PlateView
import java.io.Serializable
import java.time.LocalDate

/** The portions that can be cooked. */
private val PORTIONS = (1..6).toList()

/** What of the plate is changed in a sheet or dialog. */
sealed interface PlateEdit : Serializable {
    /** The one that it changes, if it is of a dish. */
    val dish: String?
        get() = null

    data object Place : PlateEdit

    data object Clear : PlateEdit

    data class Entry(val id: String) : PlateEdit

    data class Eat(override val dish: String) : PlateEdit

    data class Weigh(override val dish: String) : PlateEdit

    data class Rename(override val dish: String) : PlateEdit
}

/**
 * The whole plate, to change and to log. [onEdit] opens what changes a part of it in the
 * [PlateSheets].
 */
@Composable
fun PlateCard(
    core: Core,
    logger: FoodLogger,
    plate: PlateView,
    today: LocalDate,
    onEdit: (PlateEdit) -> Unit,
    onAddFood: () -> Unit,
) {
    val place = plate.place.text(today)
    val takeOff = { entry: FoodEntry -> logger.takeOff(entry.id, entry.name) }
    HuginCard(Modifier.border(ChartMark.line, Palette.accent, MaterialTheme.shapes.medium)) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                Modifier.weight(1f)
                    .clip(MaterialTheme.shapes.small)
                    .clickable(onClickLabel = stringResource(R.string.plate_change_place)) {
                        onEdit(PlateEdit.Place)
                    }
                    .heightIn(min = Space.touchTarget),
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    stringResource(R.string.plate_for, place),
                    Modifier.weight(1f, fill = false).semantics { heading() },
                    style = MaterialTheme.typography.titleMedium,
                )
                Icon(
                    painterResource(R.drawable.ic_chevron_down),
                    contentDescription = null,
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
            }
            TextButton({ onEdit(PlateEdit.Clear) }, contentPadding = PaddingValues()) {
                Text(stringResource(R.string.plate_clear))
            }
        }
        Column {
            MovingRows(plate.dishes, { it.id }, above = Space.tight) {
                DishTile(core, it, onEdit, takeOff)
            }
            MovingRows(plate.entries, { it.id }) { entry ->
                AmountRow(
                    entry.name,
                    if (entry.isEstimate) stringResource(R.string.food_source_estimate) else null,
                    LocalResources.current.amount(entry.food, entry.base, entry.amount),
                    entry.kcal,
                    onAmount = { onEdit(PlateEdit.Entry(entry.id)) },
                    onRemove = { takeOff(entry) },
                )
            }
            AddRow(onAddFood)
            Appearing(plate.canCook) { Cook(core) }
        }
        Total(plate.totals.kcal, plate.totals.protein, plate.totals.carbs, plate.totals.fat)
        MainButton(
            stringResource(R.string.plate_log_to, place),
            { logger.logPlate(plate.place, today) },
            enabled = !logger.isLogging,
        )
    }
}

/** What a list of foods adds up to. */
@Composable
fun Total(kcal: Double, protein: Double, carbs: Double, fat: Double) {
    Text(
        stringResource(R.string.food_kcal, kcal),
        style = MaterialTheme.typography.headlineSmall,
    )
    MacroGrams(protein, carbs, fat)
}

/**
 * A food with its amount in a pill, and a cross that takes it off. In large type the name stands
 * above. The name does the same as the pill without [onName].
 */
@Composable
fun AmountRow(
    name: String,
    about: String?,
    amount: String,
    kcal: Double,
    onAmount: () -> Unit,
    onRemove: () -> Unit,
    onName: (() -> Unit)? = null,
    pill: Color = Palette.ground,
    extra: (@Composable () -> Unit)? = null,
) {
    val title =
        @Composable { modifier: Modifier ->
            Column(
                modifier
                    .clickable(onClick = onName ?: onAmount)
                    .heightIn(min = Space.touchTarget)
                    .padding(vertical = Space.tight),
                verticalArrangement = Arrangement.Center,
            ) {
                Text(name, style = MaterialTheme.typography.bodyLarge)
                about?.let { Caption(it) }
                extra?.invoke()
            }
        }
    val numbers: @Composable RowScope.() -> Unit = {
        AmountPill(stringResource(R.string.amount_change, name), amount, pill, onAmount)
        if (isLargeFont()) Column(Modifier.weight(1f)) {}
        Text(
            stringResource(R.string.food_kcal_number, kcal),
            Modifier.widthIn(min = IconSize.mark),
            textAlign = TextAlign.End,
            style = MaterialTheme.typography.labelLarge,
        )
        // Its cross stands at the edge, and the room to tap goes on beyond it.
        IconButton(onRemove, Modifier.offset(x = Space.gap).size(Space.touchTarget)) {
            Icon(
                painterResource(R.drawable.ic_close),
                stringResource(R.string.plate_take_off, name),
                Modifier.size(IconSize.small),
                tint = Palette.muted,
            )
        }
    }
    Column {
        if (isLargeFont()) title(Modifier.fillMaxWidth())
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (!isLargeFont()) title(Modifier.weight(1f))
            numbers()
        }
        HorizontalDivider(color = Palette.track)
    }
}

@Composable
private fun AmountPill(
    description: String,
    amount: String,
    color: Color,
    onClick: () -> Unit,
) {
    val spoken = stringResource(R.string.food_name_and_amount, amount, description)
    Surface(
        onClick,
        Modifier.semantics { contentDescription = spoken },
        shape = CircleShape,
        color = color,
    ) {
        Row(
            Modifier.heightIn(min = IconSize.mark).padding(horizontal = Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(amount, style = MaterialTheme.typography.labelLarge)
        }
    }
}

/** "Add another food" */
@Composable
fun AddRow(onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(R.drawable.ic_plus),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = Palette.accent,
        )
        Text(
            stringResource(R.string.plate_add_another),
            color = Palette.accent,
            style = MaterialTheme.typography.labelLarge,
        )
    }
    HorizontalDivider(color = Palette.track)
}

/** Unfolds the portions; choosing one makes the foods a dish. */
@Composable
private fun Cook(core: Core) {
    var isAsked by rememberSaveable { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth()
            .clickable(role = Role.Button) { isAsked = !isAsked }
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        PotIcon()
        Text(
            stringResource(R.string.dish_question),
            Modifier.weight(1f),
            style = MaterialTheme.typography.bodyLarge,
        )
        Chevron()
    }
    Appearing(isAsked) {
        Caption(stringResource(R.string.dish_portions_question))
        Portions(chosen = null) { portions -> core.send { it.cookDish(portions.toUInt()) } }
    }
    HorizontalDivider(color = Palette.track)
}

@Composable
private fun Portions(chosen: Int?, onPick: (Int) -> Unit) {
    PillPicker<Int?>(
        PORTIONS,
        chosen,
        label = { it.toString() },
        onPick = { it?.let(onPick) },
    )
}

@Composable
private fun PotIcon() {
    Icon(
        painterResource(R.drawable.ic_pot),
        contentDescription = null,
        Modifier.size(IconSize.large),
        tint = Palette.muted,
    )
}

/** Foods that were cooked together: for how many, how much is eaten, and what is in the pot. */
@Composable
private fun DishTile(
    core: Core,
    dish: PlateDish,
    onEdit: (PlateEdit) -> Unit,
    onTakeOff: (FoodEntry) -> Unit,
) {
    var isOpen by rememberSaveable(dish.id) { mutableStateOf(false) }
    Column(
        Modifier.fillMaxWidth()
            .background(Palette.ground, MaterialTheme.shapes.small)
            .padding(horizontal = Space.gap, vertical = Space.tight),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PotIcon()
            Text(
                dish.name,
                Modifier.weight(1f),
                style = MaterialTheme.typography.titleMedium,
            )
            IconButton({ onEdit(PlateEdit.Rename(dish.id)) }, Modifier.size(Space.touchTarget)) {
                Icon(
                    painterResource(R.drawable.ic_pencil),
                    stringResource(R.string.dish_rename),
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
            }
        }
        Caption(stringResource(R.string.dish_portions_question))
        Portions(dish.portions.toInt()) { portions ->
            core.send { it.setDishPortions(dish.id, portions.toUInt()) }
        }
        ValueRow(
            stringResource(R.string.dish_eat),
            LocalResources.current.dishAmount(dish.eaten),
            { onEdit(PlateEdit.Eat(dish.id)) },
        ) {
            Text(
                stringResource(R.string.food_kcal_number, dish.kcal),
                style = MaterialTheme.typography.labelLarge,
            )
        }
        val foods = dish.entries.size
        FoldRow(
            stringResource(
                R.string.dish_pot,
                pluralStringResource(R.plurals.food_count, foods, foods),
                dish.kcalOfPot,
            ),
            isOpen,
        ) {
            isOpen = !isOpen
        }
        Column { Appearing(isOpen) { Pot(core, dish, onEdit, onTakeOff) } }
    }
}

@Composable
private fun Pot(
    core: Core,
    dish: PlateDish,
    onEdit: (PlateEdit) -> Unit,
    onTakeOff: (FoodEntry) -> Unit,
) {
    Column {
        MovingRows(dish.entries, { it.id }) { entry ->
            AmountRow(
                entry.name,
                if (entry.isEstimate) stringResource(R.string.food_source_estimate) else null,
                LocalResources.current.amount(entry.food, entry.base, entry.amount),
                entry.kcal,
                onAmount = { onEdit(PlateEdit.Entry(entry.id)) },
                onRemove = { onTakeOff(entry) },
                pill = Palette.surface,
            )
        }
        ValueRow(
            stringResource(R.string.dish_weight),
            dish.weight?.let { stringResource(R.string.food_amount_g, it.short()) }
                ?: stringResource(R.string.dish_weight_add),
            { onEdit(PlateEdit.Weigh(dish.id)) },
        )
        TextButton(
            { core.send { it.uncookDish(dish.id) } },
            contentPadding = PaddingValues(),
        ) {
            Text(stringResource(R.string.dish_undo))
        }
    }
}

/** Something of a dish with its [value], which a tap changes. */
@Composable
private fun ValueRow(
    name: String,
    value: String,
    onClick: () -> Unit,
    end: @Composable () -> Unit = {},
) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(name, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        AmountPill(name, value, Palette.surface, onClick)
        end()
    }
}
