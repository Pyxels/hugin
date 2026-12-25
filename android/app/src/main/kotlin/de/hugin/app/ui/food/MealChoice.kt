package de.hugin.app.ui.food

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.DropdownMenu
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
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.MenuItem
import de.hugin.app.ui.components.TitleAndAction
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.Meal
import de.hugin.bridge.dayAt
import de.hugin.bridge.foodPlace
import java.time.LocalDate
import java.time.LocalDateTime

/** Where Add food and its plate log to. */
class MealChoice(val meal: MealOnDay, val today: LocalDate, val onMeal: (Meal) -> Unit)

/** Without an [initial] meal, day and meal follow the clock until there is a [pick]. */
@Composable
fun mealChoice(
    initial: MealOnDay?,
    pick: MealOnDay?,
    now: LocalDateTime,
    onPick: (MealOnDay) -> Unit,
): MealChoice {
    val ofClock = remember(now) { MealOnDay(foodPlace(now)) }
    val meal = pick ?: initial ?: ofClock
    return MealChoice(meal, dayAt(now), onMeal = { onPick(meal.copy(meal = it)) })
}

/** Names the meal and opens the choice of it, with the kcal [left] of its day. */
@Composable
fun MealHeader(choice: MealChoice, left: Int?, button: @Composable () -> Unit) {
    val meal = choice.meal
    var choosing by remember { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        button()
        TitleAndAction(isForm = true) {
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
                            stringResource(meal.meal.label).let {
                                if (isLargeFont()) it else stringResource(R.string.food_add_to, it)
                            },
                            Modifier.semantics { heading() },
                            style = MaterialTheme.typography.titleLarge,
                        )
                        if (meal.day != choice.today) OtherDay(meal.day)
                        left?.let {
                            Caption(leftText(it, R.string.food_kcal_left, R.string.food_kcal_over))
                        }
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
                        MenuItem(
                            it.icon,
                            stringResource(it.label),
                            tint = if (it == meal.meal) Palette.accent else Palette.muted,
                        ) {
                            choice.onMeal(it)
                            choosing = false
                        }
                    }
                }
            }
        }
    }
}
