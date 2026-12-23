package de.hugin.app.ui.weight

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LineChart
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.WeightChart
import de.hugin.bridge.WeightEntry
import de.hugin.bridge.WeightRange
import java.time.LocalDate

/** The trend over a range and every entry. [onEdit] opens the sheet for a day. */
@Composable
fun WeightScreen(core: Core, today: LocalDate, onBack: () -> Unit, onEdit: (LocalDate) -> Unit) {
    var range by rememberSaveable { mutableStateOf(WeightRange.MONTH) }
    val loaded = core.query(range, today) { it.weightScreen(range, today) }
    Scaffold { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Box(Modifier.padding(Space.screen)) {
                SubHeader(stringResource(R.string.weight), onBack) {
                    RoundButton(
                        R.drawable.ic_plus,
                        stringResource(R.string.weight_log),
                        onClick = { onEdit(today) },
                        contentColor = Palette.accent,
                    )
                }
            }
            if (loaded == null) return@Column
            val screen = loaded.value
            LazyColumn(
                contentPadding =
                    PaddingValues(
                        start = Space.screen,
                        end = Space.screen,
                        bottom = Space.screen,
                    )
            ) {
                item {
                    HuginCard(Modifier.padding(bottom = Space.gap)) {
                        if (screen == null) {
                            Text(
                                stringResource(R.string.weight_none),
                                color = Palette.muted,
                                style = MaterialTheme.typography.bodyLarge,
                            )
                        } else {
                            Trend(screen.trendKg, screen.weeklyChangeKg)
                            RangePicker(range, onPick = { range = it })
                            TrendChart(screen.chart)
                        }
                    }
                }
                if (screen != null) {
                    item { EntriesTitle() }
                    items(screen.entries, key = { it.day.toEpochDay() }) { entry ->
                        EntryRow(
                            entry,
                            isLast = entry === screen.entries.last(),
                            onClick = { onEdit(entry.day) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun Trend(kg: Double, weeklyChangeKg: Double?) {
    Text(
        stringResource(R.string.weight_trend),
        color = Palette.muted,
        style = MaterialTheme.typography.bodyMedium,
    )
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            stringResource(R.string.weight_kg, kg),
            style = MaterialTheme.typography.displaySmall,
        )
        weeklyChangeKg?.let { WeeklyChange(it) }
    }
}

@Composable
private fun RangePicker(selected: WeightRange, onPick: (WeightRange) -> Unit) {
    Row(Modifier.fillMaxWidth().selectableGroup()) {
        WeightRange.entries.forEach { range ->
            val isSelected = range == selected
            Box(
                Modifier.weight(1f).heightIn(min = Space.touchTarget).clip(CircleShape).selectable(
                    isSelected,
                    role = Role.RadioButton,
                ) {
                    onPick(range)
                },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    stringResource(range.label()),
                    Modifier.background(
                            if (isSelected) Palette.accent else Palette.surface,
                            CircleShape,
                        )
                        .padding(horizontal = Space.gap, vertical = Space.tight),
                    color = if (isSelected) Palette.onAccent else Palette.muted,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
    }
}

private fun WeightRange.label() =
    when (this) {
        WeightRange.MONTH -> R.string.weight_range_month
        WeightRange.THREE_MONTHS -> R.string.weight_range_three_months
        WeightRange.YEAR -> R.string.weight_range_year
        WeightRange.ALL -> R.string.weight_range_all
    }

@Composable
private fun TrendChart(chart: WeightChart) {
    LineChart(chart.trend, chart.entries)
    val isOneDay = chart.start == chart.end
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = if (isOneDay) Arrangement.End else Arrangement.SpaceBetween,
    ) {
        if (!isOneDay) DateLabel(chart.start)
        DateLabel(chart.end)
    }
}

@Composable
private fun DateLabel(day: LocalDate) {
    Text(day.short(), color = Palette.muted, style = MaterialTheme.typography.bodySmall)
}

// The entries are one card, drawn row by row so that years of them scroll lazily.

@Composable
private fun EntriesTitle() {
    Text(
        stringResource(R.string.weight_entries),
        Modifier.fillMaxWidth()
            .background(
                Palette.surface,
                RoundedCornerShape(topStart = Radius.card, topEnd = Radius.card),
            )
            .padding(start = Space.card, top = Space.card, end = Space.card),
        color = Palette.muted,
        style = MaterialTheme.typography.bodyMedium,
    )
}

@Composable
private fun EntryRow(entry: WeightEntry, isLast: Boolean, onClick: () -> Unit) {
    val bottom = if (isLast) Radius.card else 0.dp
    Row(
        Modifier.fillMaxWidth()
            .clip(RoundedCornerShape(bottomStart = bottom, bottomEnd = bottom))
            .background(Palette.surface)
            .clickable(onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(horizontal = Space.card),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(entry.day.withWeekday(), style = MaterialTheme.typography.bodyLarge)
        Text(
            stringResource(R.string.weight_kg, entry.kg),
            style = MaterialTheme.typography.labelLarge,
        )
    }
}
