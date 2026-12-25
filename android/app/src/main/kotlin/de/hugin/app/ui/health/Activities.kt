package de.hugin.app.ui.health

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardTitle
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.cardRow
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.duration
import de.hugin.app.ui.long
import de.hugin.app.ui.plan.DOT
import de.hugin.app.ui.plan.IconRow
import de.hugin.app.ui.plan.sizes
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthActivityRow
import de.hugin.bridge.HealthInPlan
import de.hugin.bridge.Sport
import java.time.LocalDate
import java.time.YearMonth

/** Every activity, a card for each month with its hours. */
@Composable
fun ActivitiesScreen(core: Core, today: LocalDate, onBack: () -> Unit, onOpen: (Long) -> Unit) {
    val all = core.query(today) { it.healthActivities(today) }?.value
    Scaffold { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Box(Modifier.padding(Space.screen)) {
                SubHeader(
                    stringResource(R.string.activities),
                    onBack,
                    all?.since?.let {
                        stringResource(
                            R.string.activities_since,
                            all.count.toString(),
                            it.year.toString(),
                        )
                    },
                )
            }
            if (all == null) return@Column
            if (all.months.isEmpty()) {
                HuginCard(Modifier.padding(horizontal = Space.screen)) {
                    NoneText(stringResource(R.string.activities_none))
                }
            }
            LazyColumn(
                contentPadding =
                    PaddingValues(
                        start = Space.screen,
                        end = Space.screen,
                        bottom = Space.screen,
                    )
            ) {
                all.months.forEach { month ->
                    item(key = month.month.toString(), contentType = "month") {
                        Box(
                            Modifier.movingRow(this)
                                .padding(horizontal = Space.tight, vertical = Space.gap)
                        ) {
                            val title = YearMonth.from(month.month)
                            CardTitle(
                                if (title.year == today.year) title.month.long() else title.long(),
                                duration(month.minutes),
                            )
                        }
                    }
                    itemsIndexed(
                        month.activities,
                        key = { _, row -> row.activity.id },
                        contentType = { _, _ -> "activity" },
                    ) { i, row ->
                        ActivityRow(
                            row,
                            Modifier.movingRow(this)
                                .cardRow(i == 0, i == month.activities.lastIndex)
                                .padding(
                                    start = Space.card,
                                    top = if (i == 0) Space.gap else 0.dp,
                                    end = Space.card,
                                    bottom =
                                        if (i == month.activities.lastIndex) Space.gap else 0.dp,
                                ),
                        ) {
                            onOpen(row.activity.id)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ActivityRow(row: HealthActivityRow, modifier: Modifier, onClick: () -> Unit) {
    val activity = row.activity
    val day = activity.day
    val details =
        listOf(stringResource(R.string.activity_day, day.dayOfWeek.short(), day.dayOfMonth)) +
            sizes(minutes = null, activity.distance, activity.climb) +
            listOfNotNull(
                stringResource(R.string.activity_not_planned).takeIf {
                    row.plan is HealthInPlan.Extra
                }
            )
    IconRow(
        activity.sport.icon(),
        onClick,
        modifier,
        end = {
            activity.minutes?.let {
                Text(duration(it), style = MaterialTheme.typography.labelLarge)
            }
        },
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                row.plan.title(activity),
                Modifier.weight(1f, fill = false),
                style = MaterialTheme.typography.bodyLarge,
            )
            EffortMark(row.plan)
        }
        Caption(details.joinToString(DOT))
    }
}

@DrawableRes
fun Sport.icon(): Int =
    when (this) {
        Sport.RUN -> R.drawable.ic_run
        Sport.WALK -> R.drawable.ic_steps
        Sport.RIDE -> R.drawable.ic_bike
        Sport.SWIM -> R.drawable.ic_water
        Sport.STRENGTH -> R.drawable.ic_dumbbell
        Sport.OTHER -> R.drawable.ic_pulse
    }
