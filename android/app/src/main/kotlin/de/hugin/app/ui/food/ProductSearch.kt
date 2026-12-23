package de.hugin.app.ui.food

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import de.hugin.app.Asked
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.cardRow
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FoodLookup
import de.hugin.bridge.ProductHit

/** Below the foods on the phone: asks Open Food Facts for [text] when tapped, and what it found. */
fun LazyListScope.productSearch(finder: ProductFinder, text: String, onSearch: () -> Unit) {
    val asked = finder.search?.takeIf { it.text == text }
    val hits = asked?.answer
    if (hits == null) {
        item { SearchCard(asked, onSearch) }
        return
    }
    if (hits.isEmpty()) {
        item {
            HuginCard(Modifier.padding(top = Space.gap)) {
                Note(stringResource(R.string.products_none_found))
            }
        }
        return
    }
    item { HitsTitle() }
    itemsIndexed(hits) { index, hit ->
        HitRow(
            hit,
            finder.lookup?.takeIf { it.text == hit.code },
            isLast = index == hits.lastIndex,
            onClick = { finder.pick(hit) },
        )
    }
}

/** The button, and why the last try failed. */
@Composable
private fun SearchCard(asked: Asked<List<ProductHit>>?, onSearch: () -> Unit) {
    val isWaiting = asked?.isWaiting == true
    HuginCard(
        Modifier.padding(top = Space.gap),
        onSearch.takeUnless { isWaiting },
        PaddingValues(horizontal = Space.card, vertical = Space.tight),
    ) {
        Row(
            Modifier.heightIn(min = Space.touchTarget),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painterResource(R.drawable.ic_search),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = Palette.accent,
            )
            Column {
                Text(
                    stringResource(
                        if (isWaiting) R.string.products_searching else R.string.products_search
                    ),
                    style = MaterialTheme.typography.labelLarge,
                )
                asked?.error?.let { Problem(it.text()) }
            }
        }
        if (isWaiting) LinearProgressIndicator(Modifier.fillMaxWidth())
    }
}

@Composable
private fun HitsTitle() {
    Text(
        stringResource(R.string.food_source_products),
        Modifier.padding(top = Space.gap)
            .fillMaxWidth()
            .cardRow(isFirst = true, isLast = false)
            .padding(start = Space.card, top = Space.card, end = Space.card),
        color = Palette.muted,
        style = MaterialTheme.typography.bodyMedium,
    )
}

/** [asked] is about this product: it is loaded when it is chosen. */
@Composable
private fun HitRow(
    hit: ProductHit,
    asked: Asked<FoodLookup>?,
    isLast: Boolean,
    onClick: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth()
            .cardRow(isFirst = false, isLast)
            .clickable(onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(horizontal = Space.card, vertical = Space.tight)
            .padding(bottom = if (isLast) Space.tight else 0.dp),
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(hit.name, style = MaterialTheme.typography.bodyLarge)
            val error = asked?.error
            if (error != null) {
                Problem(error.text())
            } else if (asked != null) {
                Note(stringResource(R.string.products_loading))
            } else {
                hit.about()?.let { Note(it) }
            }
        }
        Icon(
            painterResource(R.drawable.ic_chevron_right),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = Palette.muted,
        )
    }
}

/** Brand, 500 g */
@Composable
private fun ProductHit.about(): String? {
    val brand = brand ?: return quantity
    val quantity = quantity ?: return brand
    return stringResource(R.string.products_about, brand, quantity)
}

@Composable
private fun Note(text: String) {
    Text(text, color = Palette.muted, style = MaterialTheme.typography.bodySmall)
}

@Composable
private fun Problem(text: String) {
    Text(
        text,
        color = MaterialTheme.colorScheme.error,
        style = MaterialTheme.typography.bodySmall,
    )
}
