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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import de.hugin.app.R
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

enum class Tab(@param:DrawableRes val icon: Int, @param:StringRes val label: Int) {
    Today(R.drawable.ic_today, R.string.tab_today),
    Habits(R.drawable.ic_habits, R.string.habits),
}

/** The tabs around the centre "+". The others come with their features, two on each side. */
@Composable
fun BottomBar(current: Tab, onTab: (Tab) -> Unit, onAdd: () -> Unit) {
    Surface(color = Palette.surface, shadowElevation = Space.lift) {
        Row(
            Modifier.fillMaxWidth().navigationBarsPadding().padding(Space.tight).selectableGroup(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TabButton(Tab.Today, current, onTab)
            RoundButton(
                R.drawable.ic_plus,
                stringResource(R.string.weight_log),
                onAdd,
                size = Space.addButton,
                color = Palette.accent,
                contentColor = Palette.onAccent,
            )
            TabButton(Tab.Habits, current, onTab)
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
        Text(
            stringResource(tab.label),
            color = color,
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}
