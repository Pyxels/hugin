package de.hugin.app.ui.food

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/** What the centre "+" logs. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AddSheet(onFood: () -> Unit, onWeight: () -> Unit, onClose: () -> Unit) {
    HuginSheet(onClose) {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            Tile(R.drawable.ic_food, stringResource(R.string.food), onFood)
            Tile(R.drawable.ic_weight, stringResource(R.string.weight), onWeight)
        }
    }
}

@Composable
private fun RowScope.Tile(@DrawableRes icon: Int, label: String, onClick: () -> Unit) {
    Surface(
        onClick,
        Modifier.weight(1f),
        shape = MaterialTheme.shapes.small,
        color = Palette.ground,
    ) {
        Column(
            Modifier.fillMaxWidth().padding(Space.card),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Space.tight),
        ) {
            Icon(
                painterResource(icon),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = Palette.accent,
            )
            Text(label, style = MaterialTheme.typography.labelLarge)
        }
    }
}
