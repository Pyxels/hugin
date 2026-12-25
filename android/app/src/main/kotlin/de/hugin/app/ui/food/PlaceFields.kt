package de.hugin.app.ui.food

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.components.DayPicker
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.Meal
import java.time.LocalDate

/** The meals of a day, in its order. */
private val MealsOfDay = listOf(Meal.BREAKFAST, Meal.LUNCH, Meal.SNACKS, Meal.DINNER)

/** The day and meal something goes to: yesterday, today or any day before, and one of the meals. */
@Composable
fun PlaceFields(place: MealOnDay, today: LocalDate, onPick: (MealOnDay) -> Unit) {
    var isPickingDay by rememberSaveable { mutableStateOf(false) }
    val yesterday = today.minusDays(1)
    val isOther = place.day != today && place.day != yesterday
    Choices(
        listOf(
            Choice(stringResource(R.string.move_yesterday), place.day == yesterday) {
                onPick(place.copy(day = yesterday))
            },
            Choice(stringResource(R.string.move_today), place.day == today) {
                onPick(place.copy(day = today))
            },
            Choice(
                if (isOther) place.day.dayAndMonth() else stringResource(R.string.move_other_day),
                isOther,
            ) {
                isPickingDay = true
            },
        ),
        perRow = 3,
    )
    Choices(
        MealsOfDay.map { meal ->
            Choice(stringResource(meal.label), place.meal == meal, meal.icon) {
                onPick(place.copy(meal = meal))
            }
        },
        perRow = 2,
    )
    if (isPickingDay) {
        DayPicker(
            place.day,
            today,
            onPick = { onPick(place.copy(day = it)) },
            onClose = { isPickingDay = false },
        )
    }
}

private class Choice(
    val text: String,
    val isChosen: Boolean,
    @param:DrawableRes val icon: Int? = null,
    val onPick: () -> Unit,
)

@Composable
private fun Choices(choices: List<Choice>, perRow: Int) {
    Column(
        Modifier.selectableGroup(),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        choices.chunked(if (isLargeFont()) 1 else perRow).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(Space.tight)) {
                row.forEach { ChoicePill(it, Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun ChoicePill(choice: Choice, modifier: Modifier) {
    Surface(
        modifier.selectable(choice.isChosen, role = Role.RadioButton, onClick = choice.onPick),
        shape = CircleShape,
        color = if (choice.isChosen) Palette.accent else Palette.ground,
        contentColor = if (choice.isChosen) Palette.onAccent else Palette.text,
    ) {
        Row(
            Modifier.fillMaxWidth()
                .heightIn(min = Space.touchTarget)
                .padding(horizontal = Space.gap, vertical = Space.tight),
            horizontalArrangement = Arrangement.spacedBy(Space.tight, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            choice.icon?.let {
                Icon(painterResource(it), contentDescription = null, Modifier.size(IconSize.small))
            }
            Text(
                choice.text,
                textAlign = TextAlign.Center,
                style = MaterialTheme.typography.labelLarge,
            )
        }
    }
}
