package de.hugin.app.ui.components

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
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
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Density
import de.hugin.app.R
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

enum class Tab(@param:DrawableRes val icon: Int, @param:StringRes val label: Int) {
    Today(R.drawable.ic_today, R.string.tab_today),
    Food(R.drawable.ic_food, R.string.food),
    Habits(R.drawable.ic_habits, R.string.habits),
    Health(R.drawable.ic_heart, R.string.health),
}

/** Larger labels would not fit beside each other. */
private const val MAX_LABEL_SCALE = 1.3f

/** Above what the system shows at the bottom. */
val BottomBarHeight = Space.addButton + Space.tight * 2

/** The tabs around the centre "+". */
@Composable
fun BottomBar(current: Tab, onTab: (Tab) -> Unit, onAdd: () -> Unit) {
    Surface(color = Palette.surface, shadowElevation = Space.lift) {
        Row(
            Modifier.fillMaxWidth().navigationBarsPadding().padding(Space.tight).selectableGroup(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(Modifier.weight(1f)) {
                TabButton(Tab.Today, current, onTab)
                TabButton(Tab.Food, current, onTab)
            }
            RoundButton(
                R.drawable.ic_plus,
                stringResource(R.string.add),
                onAdd,
                size = Space.addButton,
                color = Palette.accent,
                contentColor = Palette.onAccent,
            )
            Row(Modifier.weight(1f)) {
                TabButton(Tab.Habits, current, onTab)
                TabButton(Tab.Health, current, onTab)
            }
        }
    }
}

@Composable
private fun RowScope.TabButton(tab: Tab, current: Tab, onTab: (Tab) -> Unit) {
    val color = if (tab == current) Palette.accent else Palette.muted
    Column(
        Modifier.weight(1f).heightIn(min = Space.touchTarget).clip(CircleShape).selectable(
            tab == current,
            role = Role.Tab,
        ) {
            onTab(tab)
        },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(
            painterResource(tab.icon),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = color,
        )
        val density = LocalDensity.current
        val scale = density.fontScale.coerceAtMost(MAX_LABEL_SCALE)
        CompositionLocalProvider(LocalDensity provides Density(density.density, scale)) {
            Text(
                stringResource(tab.label),
                color = color,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}
