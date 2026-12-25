package de.hugin.app.ui.targets

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.BiasAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SegmentBar
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.weight.LogWeight
import de.hugin.app.ui.weight.about
import de.hugin.app.ui.weight.text
import de.hugin.bridge.ExpenditureOrigin
import de.hugin.bridge.PaceBar
import de.hugin.bridge.PaceState
import de.hugin.bridge.TargetGoal
import de.hugin.bridge.TargetsScreen
import de.hugin.bridge.WeightPace
import java.time.LocalDate

private enum class Sheet {
    Goal,
    Macros,
    HigherDays,
    Floor,
    Expenditure,
}

/** The goal and the pace, the week, and how the calorie target comes about. */
@Composable
fun FoodAndWeightScreen(
    core: Core,
    today: LocalDate,
    onBack: () -> Unit,
    onLogWeight: () -> Unit,
    onOpenDay: (LocalDate) -> Unit,
    onOpenChanges: () -> Unit,
    onOpenWeighIns: () -> Unit,
) {
    var sheet by rememberSaveable { mutableStateOf<Sheet?>(null) }
    val page = core.query(today) { it.foodAndWeight(today) }?.value
    Scaffold { padding ->
        if (page == null) return@Scaffold
        val pager = rememberWeekPager(page, today)
        val monday = page.firstWeek.plusWeeks(pager.currentPage.toLong())
        val week = core.query(monday, today) { it.foodWeek(monday, today) }?.value
        if (week == null) return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(vertical = Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            val sides = Modifier.padding(horizontal = Space.screen)
            Box(sides) { SubHeader(stringResource(R.string.food_and_weight), onBack) }
            val targets = page.targets
            Box(sides) {
                when (targets) {
                    is TargetsScreen.Setup ->
                        Setup(page.pace, targets, onLogWeight, onOpen = { sheet = it })
                    is TargetsScreen.Targets ->
                        GoalCard(page.pace, targets, onLogWeight, onOpen = { sheet = Sheet.Goal })
                }
            }
            FoodWeeks(core, pager, page.firstWeek, week, today, sides, onOpenDay)
            val sum = page.sum
            Box(sides) {
                if (targets is TargetsScreen.Targets && sum != null) {
                    TargetCard(
                        sum,
                        targets,
                        today,
                        onFollow = { follows ->
                            core.send { it.setCaloriesFollowTraining(follows, today) }
                        },
                        TargetLinks(
                            onChanges = onOpenChanges,
                            onMacros = { sheet = Sheet.Macros },
                            onHigherDays = { sheet = Sheet.HigherDays },
                            onFloor = { sheet = Sheet.Floor },
                            onBurned = { sheet = Sheet.Expenditure },
                            onWeighIns = onOpenWeighIns,
                        ),
                    )
                } else {
                    HuginCard(contentPadding = RowsPadding) {
                        ValueRow(stringResource(R.string.weigh_ins), null, onOpenWeighIns)
                    }
                }
            }
        }
    }
    val targets = page?.targets ?: return
    val (choice, kcal) =
        when (targets) {
            is TargetsScreen.Setup -> targets.choice to targets.expenditure?.kcal
            is TargetsScreen.Targets -> targets.choice to targets.expenditure.kcal
        }
    val close = { sheet = null }
    when (sheet) {
        null -> {}
        Sheet.Goal -> GoalSheet(core, choice, today, close)
        Sheet.Macros -> MacrosSheet(core, choice, today, close)
        Sheet.HigherDays -> HigherDaysSheet(core, choice, today, close)
        Sheet.Floor -> FloorSheet(core, choice, today, close)
        Sheet.Expenditure ->
            ExpenditureSheet(core, kcal, targets is TargetsScreen.Setup, today, close)
    }
}

/** What was chosen, and the weight against it. A tap changes the goal. */
@Composable
private fun GoalCard(
    pace: WeightPace,
    targets: TargetsScreen.Targets,
    onLogWeight: () -> Unit,
    onOpen: () -> Unit,
) {
    val choice = targets.choice
    val outlook = targets.outlook
    EditCard(stringResource(R.string.target_goal), onOpen) {
        Column {
            Text(
                goalText(choice.goal, outlook.goalKg),
                style = MaterialTheme.typography.headlineSmall,
            )
            if (choice.goal != TargetGoal.HOLD) Caption(percentOfWeight(choice.weeklyPercent))
            Appearing(outlook.takeIf { it.isOffGoal }, above = Space.tight) { OffGoal(it) }
        }
        HorizontalDivider(color = Palette.track)
        Pace(pace, onLogWeight)
    }
}

@Composable
private fun Pace(pace: WeightPace, onLogWeight: () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
        Text(pace.state.text(), style = MaterialTheme.typography.titleMedium)
        when (val state = pace.state) {
            is PaceState.Known -> {
                pace.bar?.let { PaceToGoal(it, pace.about().orEmpty()) }
                pace.verdict?.let {
                    Caption(stringResource(R.string.pace_over_weeks, it.text()))
                }
            }
            is PaceState.Early -> {
                Caption(pace.about().orEmpty())
                SegmentBar(state.days.toInt(), state.needed.toInt())
                Caption(stringResource(R.string.pace_water))
            }
            PaceState.Paused -> LogWeight(onLogWeight)
        }
    }
}

/** The pace as a bar up to a tick at the [goal], which stands below it. */
@Composable
private fun PaceToGoal(bar: PaceBar, goal: String) {
    Column(verticalArrangement = Arrangement.spacedBy(ChartMark.dotGap)) {
        SplitBar(listOf(bar.filled to Palette.accent), ChartMark.bar, mark = bar.goal)
        Box(Modifier.fillMaxWidth()) {
            Caption(
                goal,
                Modifier.align(BiasAlignment(2 * bar.goal.toFloat() - 1, 0f)),
            )
        }
    }
}

@Composable
private fun Setup(
    pace: WeightPace,
    screen: TargetsScreen.Setup,
    onLogWeight: () -> Unit,
    onOpen: (Sheet) -> Unit,
) {
    val kg = screen.trendKg
    val start = screen.expenditure
    HuginCard {
        Text(
            stringResource(R.string.targets_about),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
        SetupRow(
            stringResource(R.string.targets_weight),
            if (kg == null) stringResource(R.string.targets_weight_missing)
            else stringResource(R.string.weight_kg, kg),
            isDone = kg != null,
            onClick = onLogWeight,
        )
        SetupRow(
            stringResource(R.string.targets_burned),
            when {
                start == null -> stringResource(R.string.targets_burned_missing)
                start.origin == ExpenditureOrigin.GARMIN ->
                    stringResource(R.string.targets_burned_garmin, start.kcal)
                else -> stringResource(R.string.food_kcal, start.kcal)
            },
            isDone = start != null,
            onClick = { onOpen(Sheet.Expenditure) },
        )
        Button(
            { onOpen(Sheet.Goal) },
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = kg != null && start != null,
        ) {
            Text(stringResource(R.string.targets_choose_goal))
        }
        if (kg != null) {
            HorizontalDivider(color = Palette.track)
            Pace(pace, onLogWeight)
        }
    }
}

/** Something the first goal needs, ticked once it is there. */
@Composable
private fun SetupRow(name: String, value: String, isDone: Boolean, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .clickable(onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (isDone) {
            Icon(
                painterResource(R.drawable.ic_done),
                contentDescription = null,
                Modifier.size(IconSize.circleSmall).background(Palette.accent, CircleShape),
                tint = Palette.onAccent,
            )
        } else {
            Box(Modifier.size(IconSize.circleSmall).background(Palette.track, CircleShape))
        }
        Column(Modifier.weight(1f)) {
            Text(name, style = MaterialTheme.typography.bodyLarge)
            Text(value, color = Palette.muted, style = MaterialTheme.typography.bodySmall)
        }
        Icon(
            painterResource(R.drawable.ic_chevron_right),
            contentDescription = null,
            Modifier.size(IconSize.large),
            tint = Palette.muted,
        )
    }
}

/** A card about something the user chose. The pencil says that a tap changes it. */
@Composable
private fun EditCard(
    label: String,
    onClick: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    HuginCard(onClick = onClick) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                label,
                Modifier.weight(1f),
                color = Palette.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
            Icon(
                painterResource(R.drawable.ic_pencil),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.muted,
            )
        }
        content()
    }
}
