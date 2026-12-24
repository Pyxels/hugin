package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanItem
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanWeekRow
import java.time.LocalDate

/**
 * All weeks with the key dates between them, opened at this week, or the months of the plan as a
 * calendar.
 */
@Composable
fun PlanWeeks(core: Core, today: LocalDate, onBack: () -> Unit, actions: PlanActions) {
    val stored = core.query { it.planShowsCalendar() }?.value
    // It changes at once, before it is written.
    var picked by remember { mutableStateOf<Boolean?>(null) }
    val isCalendar = picked ?: stored
    var selected by rememberSaveable { mutableStateOf(today) }
    val overview =
        if (isCalendar == false) core.query(today) { it.planOverview(today) }?.value else null
    Scaffold { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Box(Modifier.padding(Space.screen)) {
                SubHeader(stringResource(R.string.plan_all_weeks), onBack)
            }
            if (isCalendar == null) return@Column
            Box(Modifier.padding(start = Space.screen, end = Space.screen, bottom = Space.gap)) {
                PillPicker(
                    listOf(false, true),
                    isCalendar,
                    label = {
                        stringResource(if (it) R.string.plan_calendar else R.string.plan_list)
                    },
                    onPick = { shows ->
                        picked = shows
                        core.send { it.setPlanShowsCalendar(shows) }
                    },
                )
            }
            if (isCalendar) {
                PlanCalendar(core, selected, today, { selected = it }, actions)
                return@Column
            }
            // Composed with its rows only: the state begins at the row of this week.
            if (overview == null) return@Column
            if (overview.items.any { it is PlanItem.Week && it.week.done != null }) {
                FlowRow(
                    Modifier.padding(
                        start = Space.screen,
                        end = Space.screen,
                        bottom = Space.gap,
                    ),
                    horizontalArrangement = Arrangement.spacedBy(Space.card),
                ) {
                    BarKey(Palette.accent, stringResource(R.string.plan_key_done))
                    BarKey(Palette.accentSoft, stringResource(R.string.plan_key_planned))
                    MarkKey(stringResource(R.string.plan_key_target))
                }
            }
            val list =
                rememberSaveable(saver = LazyListState.Saver) {
                    LazyListState(overview.openAt?.toInt() ?: 0)
                }
            LazyColumn(
                state = list,
                contentPadding =
                    PaddingValues(
                        start = Space.screen,
                        end = Space.screen,
                        bottom = Space.screen,
                    ),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                if (overview.openAt == null) {
                    item("none") {
                        HuginCard(Modifier.movingRow(this)) {
                            NoneText(stringResource(R.string.plan_no_weeks))
                        }
                    }
                }
                items(overview.items, key = { it.key }, contentType = { it is PlanItem.Week }) {
                    Box(Modifier.movingRow(this)) {
                        when (it) {
                            is PlanItem.Week ->
                                WeekCard(it.week, today) { actions.onShowWeek(it.week.monday) }
                            is PlanItem.Date ->
                                Box(Modifier.padding(horizontal = Space.card)) {
                                    val date = it.date
                                    DateRow(date.draft, today) {
                                        actions.onOpen(PlanSheet.Date(date.id, date.draft.firstDay))
                                    }
                                }
                        }
                    }
                }
                item("add") {
                    Column(
                        Modifier.movingRow(this),
                        verticalArrangement = Arrangement.spacedBy(Space.gap),
                    ) {
                        Button(
                            actions.onAddWeek,
                            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                        ) {
                            Text(stringResource(R.string.plan_add_week))
                        }
                        OutlinedButton(
                            { actions.onOpen(PlanSheet.Date(null, today)) },
                            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                        ) {
                            Text(stringResource(R.string.plan_date_new))
                        }
                    }
                }
            }
        }
    }
}

private val PlanItem.key: String
    get() =
        when (this) {
            is PlanItem.Week -> week.monday.toString()
            is PlanItem.Date -> date.id
        }

@Composable
private fun WeekCard(week: PlanWeekRow, today: LocalDate, onClick: () -> Unit) {
    val minutes = week.minutes?.let { PlanNumber.WEEK_MINUTES.valueText(it) }
    val target = minutes.takeIf { week.hasTarget }
    val planned =
        minutes?.takeIf { !week.hasTarget }?.let { stringResource(R.string.plan_planned, it) }
    val done = week.done?.let { PlanNumber.WEEK_MINUTES.valueText(it) }
    val size =
        when {
            done == null -> target ?: planned
            target != null -> stringResource(R.string.plan_of_target, done, target)
            else ->
                listOfNotNull(stringResource(R.string.plan_done_amount, done), planned)
                    .joinToString(" \u00B7 ")
        }
    HuginCard(onClick = onClick) {
        StartAndEnd(
            end = {
                size?.let {
                    Text(
                        it,
                        Modifier.padding(start = Space.gap),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
        ) {
            Text(
                range(week.monday, week.sunday, today),
                style = MaterialTheme.typography.titleMedium,
            )
            if (week.isThisWeek) {
                Text(
                    stringResource(R.string.plan_this_week),
                    color = Palette.accent,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
            week.phase?.let { Caption(it) }
        }
        if (size != null) {
            // Of a week that is over the target is only a mark: nothing is planned any more.
            SplitBar(
                listOf(
                    (week.doneShare ?: 0.0) to Palette.accent,
                    (if (done == null) week.share else 0.0) to Palette.accentSoft,
                ),
                ChartMark.bar,
                mark = week.share.takeIf { done != null && target != null },
            )
        }
        WeekMarks(week.isKey, week.isLighter)
    }
}
