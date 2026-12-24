package de.hugin.app.ui.food

import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.health.named
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.Meal
import java.io.Serializable
import java.time.LocalDate
import java.time.LocalDateTime

/** The [meal] that was picked. The one of a day follows the clock until [isMealPicked]. */
data class MealPick(val meal: MealOnDay, val isMealPicked: Boolean) : Serializable

/** Where Add food and its plate log to, and what else can be picked. */
class MealChoice(
    val meal: MealOnDay,
    /** Empty without a choice of the day. */
    val days: List<LocalDate>,
    val today: LocalDate,
    val onMeal: (Meal) -> Unit,
    val onDay: (LocalDate) -> Unit,
) {
    val isDayNamed = meal.day != today && days.isEmpty()
}

/**
 * Without an [initial] meal, day and meal follow the clock until there is a [pick]. After midnight
 * there is a choice of two days, unless the [initial] meal is on another day than today.
 */
@Composable
fun mealChoice(
    initial: MealOnDay?,
    pick: MealPick?,
    now: LocalDateTime,
    onPick: (MealPick) -> Unit,
): MealChoice {
    val today = now.toLocalDate()
    val places = remember(now) { placesAt(now) }
    val meal = pick?.meal ?: initial ?: places.first()
    val isMealPicked = pick?.isMealPicked ?: (initial != null)
    val isForToday = initial == null || initial.day == today
    val hasDays = isForToday && places.size > 1 && places.any { it.day == meal.day }
    return MealChoice(
        meal,
        days = if (hasDays) places.map { it.day } else emptyList(),
        today,
        onMeal = { onPick(MealPick(meal.copy(meal = it), isMealPicked = true)) },
        onDay = { day ->
            val picked = if (isMealPicked) meal.copy(day = day) else places.first { it.day == day }
            onPick(MealPick(picked, isMealPicked))
        },
    )
}

/** The [title] names the meal and opens the choice of it. After midnight the days are below. */
@Composable
fun MealHeader(choice: MealChoice, @StringRes title: Int, button: @Composable () -> Unit) {
    val meal = choice.meal
    var choosing by remember { mutableStateOf(false) }
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        button()
        Box {
            Row(
                Modifier.clip(MaterialTheme.shapes.small)
                    .clickable(onClickLabel = stringResource(R.string.food_change_meal)) {
                        choosing = true
                    }
                    .heightIn(min = Space.touchTarget)
                    .padding(horizontal = Space.tight),
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f, fill = false)) {
                    Text(
                        stringResource(title, stringResource(meal.meal.label)),
                        Modifier.semantics { heading() },
                        style = MaterialTheme.typography.titleLarge,
                    )
                    if (choice.isDayNamed) OtherDay(meal.day)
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
                            choice.onMeal(it)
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
    if (choice.days.isNotEmpty()) {
        PillPicker(choice.days, meal.day, { it.named(choice.today) }, onPick = choice.onDay)
    }
}
