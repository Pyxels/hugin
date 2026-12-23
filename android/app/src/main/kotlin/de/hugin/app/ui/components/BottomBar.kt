package de.hugin.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/** Today and the centre "+". The other tabs come with their features, two on each side. */
@Composable
fun BottomBar(onAdd: () -> Unit) {
    Surface(color = Palette.surface, shadowElevation = Space.lift) {
        Row(
            Modifier.fillMaxWidth().navigationBarsPadding().padding(Space.tight),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(Modifier.weight(1f), horizontalArrangement = Arrangement.SpaceEvenly) {
                CurrentTab(R.drawable.ic_today, stringResource(R.string.tab_today))
            }
            RoundButton(
                R.drawable.ic_plus,
                stringResource(R.string.weight_log),
                onAdd,
                size = Space.addButton,
                color = Palette.accent,
                contentColor = Palette.onAccent,
            )
            Spacer(Modifier.weight(1f))
        }
    }
}

@Composable
private fun CurrentTab(@DrawableRes icon: Int, label: String) {
    Column(
        Modifier.semantics(mergeDescendants = true) { selected = true },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = Palette.accent,
        )
        Text(label, color = Palette.accent, style = MaterialTheme.typography.bodyMedium)
    }
}
