package de.hugin.app.ui.plan

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.Segments
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.cardRow
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.food.add
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.SeasonMark
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.bridge.Date
import de.hugin.bridge.Hugin
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanDate
import de.hugin.bridge.PlanDateDraft
import de.hugin.bridge.PlanDateKind
import de.hugin.bridge.PlanItem
import de.hugin.bridge.PlanOverview
import de.hugin.bridge.PlanTypicalWeekDraft
import de.hugin.bridge.PlanUsualWeek
import de.hugin.bridge.PlanWeekRow
import de.hugin.bridge.planDaysAhead
import de.hugin.bridge.planTypicalColumns
import java.time.LocalDate

/** The whole plan: all weeks as bars with what lies between them, or its months. */
@Composable
fun SeasonScreen(
    core: Core,
    today: LocalDate,
    snackbar: SnackbarHostState,
    actions: TrainingActions,
) {
    val stored = core.query { it.planShowsCalendar() }?.value
    // It changes at once, before it is written.
    var picked by remember { mutableStateOf<Boolean?>(null) }
    val isMonths = picked ?: stored
    var chosen by rememberSaveable { mutableStateOf(today) }
    val overview = core.query(today) { it.planOverview(today) to it.usualDraft() }?.value
    Scaffold(snackbarHost = { SnackbarHost(snackbar) }) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Column(
                Modifier.padding(Space.screen),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                SubHeader(stringResource(R.string.plan_season), actions.onBack) {
                    RoundButton(
                        R.drawable.ic_plus,
                        stringResource(R.string.plan_add),
                        {
                            actions.onOpen(
                                TrainingPage.Add(if (isMonths == true) chosen else today)
                            )
                        },
                    )
                }
                if (isMonths != null) {
                    Segments(
                        listOf(false, true),
                        isMonths,
                        label = {
                            stringResource(if (it) R.string.plan_months else R.string.plan_weeks)
                        },
                        onPick = { shows ->
                            picked = shows
                            core.send { it.setPlanShowsCalendar(shows) }
                        },
                    )
                }
            }
            if (isMonths == true) SeasonMonths(core, chosen, today, { chosen = it }, actions)
            // Composed with its rows only: the state begins at the row of this week.
            else if (isMonths == false && overview != null) {
                SeasonWeeks(overview.first, overview.second, today, actions)
            }
        }
    }
}

private fun Hugin.usualDraft(): PlanTypicalWeekDraft? =
    planTypicalWeeks().find { it.isUsual }?.draft

/** A row of the list, which is drawn as cards of one phase each. */
private sealed interface SeasonRow {
    val key: String

    /** Without a [name] the weeks before the first phase. */
    data class Phase(
        override val key: String,
        val name: String?,
        val from: LocalDate,
        val to: LocalDate?,
    ) : SeasonRow

    data class Week(val week: PlanWeekRow) : SeasonRow {
        override val key = week.monday.toString()
    }

    data class Date(val date: PlanDate) : SeasonRow {
        override val key = date.id
    }
}

private fun PlanOverview.rows(): List<SeasonRow> {
    val full = items.filterIsInstance<PlanItem.Week>().mapNotNull { it.week.timeOff?.id }
    return buildList {
        items.forEach { item ->
            when (item) {
                is PlanItem.Week -> {
                    val week = item.week
                    val until = week.phaseUntil
                    if (until != null) {
                        add(SeasonRow.Phase("phase ${week.monday}", week.phase, week.monday, until))
                    }
                    add(SeasonRow.Week(week))
                }
                // Its weeks show it.
                is PlanItem.Date -> if (item.date.id !in full) add(SeasonRow.Date(item.date))
            }
        }
    }
}

@Composable
private fun SeasonWeeks(
    overview: PlanOverview,
    usual: PlanTypicalWeekDraft?,
    today: LocalDate,
    actions: TrainingActions,
) {
    val rows = remember(overview) { overview.rows() }
    val list =
        rememberSaveable(saver = LazyListState.Saver) {
            val open = overview.openAt?.let { overview.items[it.toInt()] } as? PlanItem.Week
            val at = rows.indexOfFirst { it is SeasonRow.Week && it.week == open?.week }
            // One before it, to see where it is. The usual week is the first row.
            LazyListState(maxOf(at, 0))
        }
    LazyColumn(
        state = list,
        contentPadding =
            PaddingValues(
                start = Space.screen,
                end = Space.screen,
                bottom = Space.screen,
            ),
    ) {
        item("usual") { UsualWeekCard(overview.usual, usual, today, actions) }
        itemsIndexed(
            rows,
            key = { _, row -> row.key },
            contentType = { _, row -> row.javaClass },
        ) { index, row ->
            val isFirst = index == 0 || row is SeasonRow.Phase
            val isLast = index == rows.lastIndex || rows[index + 1] is SeasonRow.Phase
            Box(
                Modifier.movingRow(this)
                    .padding(top = if (isFirst) Space.gap else 0.dp)
                    .cardRow(isFirst, isLast)
                    .fillMaxWidth()
                    .padding(
                        start = Space.gap,
                        end = Space.gap,
                        top = if (isFirst) Space.gap else 0.dp,
                        bottom = if (isLast) Space.gap else 0.dp,
                    )
            ) {
                when (row) {
                    is SeasonRow.Phase -> PhaseTitle(row, today)
                    is SeasonRow.Week ->
                        WeekRow(row.week, today) {
                            actions.onShowDay(dayToShow(row.week.monday, today))
                        }
                    is SeasonRow.Date ->
                        DateRow(row.date.draft, today) {
                            actions.onOpen(TrainingPage.EditDate(row.date.id))
                        }
                }
            }
        }
        overview.raceAhead?.let { race ->
            item("fill") {
                FillUntilButton(race, actions.changes, Modifier.padding(top = Space.gap))
            }
        }
        item("add") {
            val changes = actions.changes
            LineButton(
                stringResource(R.string.plan_add_week),
                {
                    changes.make(
                        PlanChange.AddWeek,
                        changes.texts.getString(R.string.plan_week_added),
                    )
                },
                Modifier.padding(top = Space.gap)
                    .fillMaxWidth()
                    .ignoringTapsAfter(changes.isWriting, SETTLE_MILLIS),
                enabled = !changes.isWriting,
            )
        }
    }
}

/** Fills the plan up to a [race] after its last week, once it was shown. */
@Composable
fun FillUntilButton(race: PlanDate, changes: PlanChanges, modifier: Modifier = Modifier) {
    val text = stringResource(R.string.plan_fill_until, race.draft.name)
    val added = stringResource(R.string.plan_weeks_added)
    MainButton(
        text,
        { changes.propose(PlanChange.AddWeeksUntil(race.id), text, added) },
        modifier,
        enabled = !changes.isWriting,
    )
}

/** What fills the weeks, in small, and how many it does. */
@Composable
private fun UsualWeekCard(
    usual: PlanUsualWeek?,
    draft: PlanTypicalWeekDraft?,
    today: LocalDate,
    actions: TrainingActions,
) {
    HuginCard(onClick = { actions.onOpen(TrainingPage.UsualWeek(null)) }) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(
                    stringResource(R.string.plan_usual_week),
                    style = MaterialTheme.typography.titleMedium,
                )
                Caption(
                    if (usual == null) stringResource(R.string.plan_usual_none)
                    else {
                        val weeks = usual.weeks.toInt()
                        usual.planned?.let {
                            pluralStringResource(
                                R.plurals.plan_usual_used,
                                weeks,
                                usual.number.valueText(it),
                                weeks,
                            )
                        } ?: pluralStringResource(R.plurals.plan_usual_used_by, weeks, weeks)
                    }
                )
            }
            if (draft != null && !isLargeFont()) {
                val monday = mondayOf(weekPage(today))
                val columns = remember(draft, monday) { planTypicalColumns(draft, monday) }
                SmallWeek(columns, today = null, hasLetters = false)
            }
            Chevron()
        }
    }
}

@Composable
private fun PhaseTitle(row: SeasonRow.Phase, today: LocalDate) {
    FlowRow(
        Modifier.padding(horizontal = Space.tight, vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        Text(
            row.name ?: stringResource(R.string.plan_no_phase),
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleMedium,
        )
        row.to?.let { About(range(row.from, it, today)) }
    }
}

/** From here on the bar leaves no room for a word beside it. */
private const val LONG_BAR = 0.75

/** The day it begins, and its hours or km as long as they are. */
@Composable
private fun WeekRow(
    week: PlanWeekRow,
    today: LocalDate,
    onClick: () -> Unit,
) {
    val planned = week.planned
    val done = week.done
    val timeOff = week.timeOff?.draft
    val words =
        listOfNotNull(
            stringResource(R.string.plan_this_week).takeIf { week.isThisWeek },
            stringResource(R.string.plan_easy_mark).takeIf { week.isLighter },
            stringResource(R.string.plan_big_mark).takeIf { week.isKey },
        )
    val isOver = done != null && !week.isThisWeek
    val shown = if (isOver) done else planned
    val isLeast = if (isOver) week.doneIsLeast else week.plannedIsLeast
    val description =
        listOfNotNull(
                stringResource(R.string.plan_week_spoken, weekRange(week.monday, today)),
                done?.let {
                    stringResource(
                        R.string.plan_done_amount,
                        week.number.valueText(it, week.doneIsLeast),
                    )
                },
                planned?.let {
                    stringResource(
                        if (week.hasTarget) R.string.plan_goal_amount
                        else R.string.plan_planned_amount,
                        week.number.valueText(it, week.plannedIsLeast),
                    )
                },
                timeOff?.let { timeOffSpoken(it.name) },
            )
            .plus(words)
            .joinToString()
    Row(
        Modifier.fillMaxWidth()
            .clip(MaterialTheme.shapes.small)
            .background(if (week.isThisWeek) Palette.ground else Color.Transparent)
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(horizontal = Space.tight)
            .clearAndSetSemantics { contentDescription = description },
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            week.monday.dayAndMonth(),
            // As wide as the widest, for every bar to begin at the same place.
            Modifier.widthIn(min = SeasonMark.date * LocalDensity.current.fontScale),
            color = if (week.sunday < today) Palette.muted else Palette.text,
            style = MaterialTheme.typography.labelLarge,
        )
        if (timeOff != null) {
            Row(
                Modifier.weight(1f)
                    .timeOffGround(WeekMark.corner)
                    .heightIn(min = SeasonMark.row)
                    .padding(horizontal = Space.gap, vertical = Space.tight),
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    painterResource(R.drawable.ic_suitcase),
                    contentDescription = null,
                    Modifier.size(IconSize.small),
                )
                Column {
                    Text(timeOff.name, style = MaterialTheme.typography.labelLarge)
                    Text(
                        timeOffUntil(timeOff.name, timeOff.lastDay, today),
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
            return@Row
        }
        val doneShare = week.doneShare?.takeIf { it > 0 }
        val length = maxOf(week.share, doneShare ?: 0.0)
        val measurer = rememberTextMeasurer()
        val sizeStyle = MaterialTheme.typography.labelLarge
        val wordStyle = MaterialTheme.typography.bodySmall
        val word = words.joinToString(DOT)
        val density = LocalDensity.current
        val widthOf = { text: String, style: TextStyle ->
            with(density) { measurer.measure(text, style).size.width.toDp() }
        }
        val long = shown?.let { week.number.valueText(it, isLeast) }.orEmpty()
        val short = shown?.let { week.number.valueText(it) }.orEmpty()
        val shortLeast = stringResource(R.string.plan_at_least_short, short)
        val wordWidth = widthOf(word, wordStyle)
        BoxWithConstraints(Modifier.weight(1f).height(SeasonMark.row)) {
            val lane = maxWidth
            val size =
                if (isLeast && widthOf(long, sizeStyle) > lane - Space.gap) shortLeast else long
            val sizeWidth = widthOf(size, sizeStyle)
            Lane(length, if (isOver) Palette.track else Palette.accentSoft)
            doneShare?.let { Lane(it, Palette.accent) }
            Row(
                Modifier.fillMaxSize().padding(start = Space.gap),
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val dark = lane * (doneShare ?: 0.0).toFloat()
                // Behind what is done if it does not fit into that, or for the goal of this week to
                // be
                // on the lighter part.
                val isBehind =
                    dark < Space.gap + sizeWidth ||
                        week.isThisWeek && (doneShare ?: 0.0) < length / 2
                val room = (lane - Space.gap - sizeWidth).coerceAtLeast(0.dp)
                val before = if (isBehind) dark.coerceAtMost(room) else 0.dp
                val inside = lane * length.toFloat() - before - Space.gap
                val isLong = length > LONG_BAR
                val number = if (isLong) sizeWidth else maxOf(inside, sizeWidth)
                // Where there is no room behind it either, it lies on a ground of its own.
                val ground = if (isBehind && dark > before) Palette.surface else Color.Transparent
                Box(Modifier.padding(start = before).widthIn(min = if (isLong) 0.dp else inside)) {
                    Text(
                        size,
                        Modifier.background(ground, RoundedCornerShape(WeekMark.corner)),
                        color =
                            if (doneShare != null && !isBehind) Palette.onAccent else Palette.text,
                        maxLines = 1,
                        softWrap = false,
                        style = sizeStyle,
                    )
                }
                if (before + number + Space.tight + wordWidth > lane - Space.gap * 2) return@Row
                if (isLong) Spacer(Modifier.weight(1f))
                Text(
                    word,
                    Modifier.padding(end = Space.gap),
                    maxLines = 1,
                    softWrap = false,
                    style = wordStyle,
                )
            }
        }
    }
}

@Composable
private fun Lane(share: Double, color: Color) {
    Box(
        Modifier.fillMaxWidth(share.toFloat())
            .fillMaxHeight()
            .background(color, RoundedCornerShape(WeekMark.corner))
    )
}

/** A race in black, days off hatched, a note on the ground. */
@Composable
private fun DateRow(date: PlanDateDraft, today: LocalDate, onClick: () -> Unit) {
    val isRace = date.kind == PlanDateKind.RACE
    val color = if (isRace) Palette.surface else Palette.text
    val days = planDaysAhead(date.firstDay, today)
    val shape = MaterialTheme.shapes.small
    val ground =
        when (date.kind) {
            PlanDateKind.RACE -> Modifier.background(Palette.text, shape)
            PlanDateKind.TIME_OFF -> Modifier.timeOffGround()
            PlanDateKind.NOTE -> Modifier.background(Palette.ground, shape)
        }
    Row(
        Modifier.padding(vertical = Space.tight)
            .fillMaxWidth()
            .clip(shape)
            .then(ground)
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = SeasonMark.event)
            .padding(horizontal = Space.card, vertical = Space.tight)
            .semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.card),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(date.kind.icon),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = color,
        )
        Column(Modifier.weight(1f)) {
            Text(date.name, color = color, style = MaterialTheme.typography.titleMedium)
            val day =
                if (date.firstDay == date.lastDay) date.firstDay.namedAhead(today)
                else
                    stringResource(
                        R.string.plan_range,
                        date.firstDay.namedAhead(today),
                        date.lastDay.insideAhead(today),
                    )
            val sizes = if (isRace) sizes(date.minutes, date.distance, date.climb) else listOf()
            Text(
                (listOf(day) + sizes).joinToString(DOT),
                color = color,
                style = MaterialTheme.typography.bodySmall,
            )
            date.note
                ?.takeIf { !isRace }
                ?.let {
                    Text(
                        it,
                        color = color,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
        }
        if (isRace && days > 0) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    days.toString(),
                    color = color,
                    style = MaterialTheme.typography.titleLarge,
                )
                Text(
                    pluralStringResource(R.plurals.plan_days_word, days),
                    color = color,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}
