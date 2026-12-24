package de.hugin.app.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier

/** [start] and [end] beside each other, or [end] below when the longest word does not fit there. */
@Composable
fun StartAndEnd(
    modifier: Modifier = Modifier,
    end: @Composable RowScope.() -> Unit,
    start: @Composable ColumnScope.() -> Unit,
) {
    FlowRow(
        modifier,
        horizontalArrangement = Arrangement.End,
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        // A part with a weight needs only its longest word to stay in the row.
        Column(Modifier.weight(1f), content = start)
        Row(verticalAlignment = Alignment.CenterVertically, content = end)
    }
}
