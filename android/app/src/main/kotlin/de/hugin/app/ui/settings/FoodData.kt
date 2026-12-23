package de.hugin.app.ui.settings

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.theme.Palette

private const val LICENCE = "https://creativecommons.org/licenses/by/4.0/"
private const val SOURCE = "https://blsdb.de/download"

/** The credit the licence of the food table asks for (crates/nutrition/data/README.md). */
@Composable
fun FoodDataScreen(onBack: () -> Unit) =
    GroupScreen(stringResource(R.string.food_data), onBack) {
        HuginCard {
            Text(
                stringResource(R.string.food_data_bls),
                style = MaterialTheme.typography.titleSmall,
            )
            Text(
                stringResource(R.string.food_data_changes),
                color = Palette.muted,
                style = MaterialTheme.typography.bodySmall,
            )
            Link(stringResource(R.string.food_data_licence), LICENCE)
            Link(stringResource(R.string.food_data_source), SOURCE)
        }
    }

@Composable
private fun Link(text: String, url: String) {
    val style = SpanStyle(color = Palette.accent, textDecoration = TextDecoration.Underline)
    Text(
        buildAnnotatedString {
            withLink(LinkAnnotation.Url(url, TextLinkStyles(style))) { append(text) }
        },
        style = MaterialTheme.typography.bodyMedium,
    )
}
