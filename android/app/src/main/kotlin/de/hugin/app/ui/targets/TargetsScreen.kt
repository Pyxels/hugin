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
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.CardsBelow
import de.hugin.app.ui.components.ChartDays
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LineChart
import de.hugin.app.ui.components.SegmentBar
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.food.MacroBar
import de.hugin.app.ui.food.MacroGrams
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.ExpenditureOrigin
import de.hugin.bridge.FatReason
import de.hugin.bridge.LearningState
import de.hugin.bridge.TargetChoice
import de.hugin.bridge.TargetOutlook
import de.hugin.bridge.TargetsScreen
import java.time.LocalDate

private enum class Sheet {
    Goal,
    Macros,
    HigherDays,
    Expenditure,
    TakeBack,
}

/** The goal and what follows from it, or what the first goal needs. A card opens its sheet. */
@Composable
fun TargetsScreen(core: Core, today: LocalDate, onBack: () -> Unit, onLogWeight: () -> Unit) {
    var sheet by rememberSaveable { mutableStateOf<Sheet?>(null) }
    val screen = core.query(today) { it.targetsScreen(today) }?.value
    Scaffold { padding ->
        if (screen == null) return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(stringResource(R.string.targets), onBack)
            when (screen) {
                is TargetsScreen.Setup -> Setup(screen, onLogWeight, onOpen = { sheet = it })
                is TargetsScreen.Targets ->
                    CardsBelow(listOf(screen.proposal, screen.trainingSuggestion)) {
                        Targets(core, screen, today, onOpen = { sheet = it })
                    }
            }
        }
    }
    if (screen == null) return
    val (choice, kcal) =
        when (screen) {
            is TargetsScreen.Setup -> screen.choice to screen.expenditure?.kcal
            is TargetsScreen.Targets -> screen.choice to screen.expenditure.kcal
        }
    val close = { sheet = null }
    when (sheet) {
        null -> {}
        Sheet.Goal -> GoalSheet(core, choice, today, close)
        Sheet.Macros -> MacrosSheet(core, choice, today, close)
        Sheet.HigherDays -> HigherDaysSheet(core, choice, today, close)
        Sheet.Expenditure ->
            ExpenditureSheet(core, kcal, screen is TargetsScreen.Setup, today, close)
        Sheet.TakeBack -> {
            val week = (screen as? TargetsScreen.Targets)?.trainingWeek
            // Else the dialog would come back with the next one.
            if (week?.canBeTakenBack != true) LaunchedEffect(Unit) { close() }
            else
                DeleteDialog(
                    stringResource(R.string.training_take_back_question),
                    onDelete = { core.send { it.declineTrainingCalories(week.week, today) } },
                    close,
                    action = stringResource(R.string.training_take_back),
                )
        }
    }
}

@Composable
private fun Setup(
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

@Composable
private fun Targets(
    core: Core,
    screen: TargetsScreen.Targets,
    today: LocalDate,
    onOpen: (Sheet) -> Unit,
) {
    val choice = screen.choice
    val outlook = screen.outlook
    val proposal = screen.proposal
    Column {
        Appearing(proposal, below = Space.gap, id = { it.day }) { ProposalCard(core, it) }
        Appearing(screen.trainingSuggestion, below = Space.gap, id = { it.week }) {
            TrainingCard(core, it, today)
        }
        EditCard(stringResource(R.string.target_goal), onClick = { onOpen(Sheet.Goal) }) {
            Text(
                goalText(choice.goal, choice.weeklyPercent),
                style = MaterialTheme.typography.headlineSmall,
            )
            Column {
                About(rateText(outlook.weeklyKg))
                Appearing(proposal != null, above = Space.tight) {
                    About(stringResource(R.string.target_rate_before_proposal))
                }
            }
            outlook.limit?.let { About(stringResource(it.text)) }
        }
    }
    val week = screen.trainingWeek
    Column {
        EditCard(stringResource(choice.dailyLabel), onClick = { onOpen(Sheet.Macros) }) {
            Column {
                Text(
                    stringResource(R.string.food_kcal, outlook.kcal.toDouble()),
                    style = MaterialTheme.typography.headlineSmall,
                )
                Appearing(week != null, above = Space.tight) {
                    About(stringResource(R.string.training_not_in))
                }
            }
            Macros(outlook)
        }
        Appearing(week, above = Space.gap, id = { it.week }) {
            TrainingWeekCard(it, onTakeBack = { onOpen(Sheet.TakeBack) })
        }
    }
    EditCard(stringResource(R.string.target_higher), onClick = { onOpen(Sheet.HigherDays) }) {
        Column {
            Text(choice.higherText(outlook), style = MaterialTheme.typography.bodyLarge)
            // Equal bars say nothing, and the card above has those of a week with training.
            Appearing(week == null && choice.higherDays.isNotEmpty(), above = Space.tight) {
                WeekBars(outlook)
            }
        }
        HigherAndOthers(outlook)
        outlook.higherLimitText()?.let { About(it) }
    }
    EditCard(stringResource(R.string.targets_burned), onClick = { onOpen(Sheet.Expenditure) }) {
        Text(
            stringResource(R.string.food_kcal, screen.expenditure.kcal),
            style = MaterialTheme.typography.headlineSmall,
        )
        About(stringResource(screen.expenditure.origin.text))
        Learning(screen.learning)
        val course = screen.course
        if (course.start != today) {
            LineChart(course.line, emptyList(), label = Double::short)
            ChartDays(course.start, today)
        }
        if (screen.isGoalNew) About(stringResource(R.string.expenditure_water))
    }
}

/** Saturday, Sunday: 20 % more */
@Composable
private fun TargetChoice.higherText(outlook: TargetOutlook): String =
    if (higherDays.isEmpty()) stringResource(R.string.target_higher_off)
    else {
        val percent = outlook.higherLimit ?: higherPercent
        stringResource(R.string.target_higher_on, higherDays.names(), percent.toInt())
    }

/** The protein, carbs and fat of a target, and which of them are not as chosen. */
@Composable
fun Macros(outlook: TargetOutlook) {
    MacroBar(outlook.shares, height = ChartMark.barLarge)
    MacroGrams(outlook.protein.toDouble(), outlook.carbs.toDouble(), outlook.fat.toDouble())
    outlook.proteinChosen?.let {
        About(
            stringResource(
                R.string.target_protein_given_up,
                outlook.protein.toInt(),
                it.toInt(),
            )
        )
    }
    outlook.fatGivenUp?.let {
        val text =
            when (it.reason) {
                FatReason.LEAST -> R.string.target_fat_least
                FatReason.BELOW_LEAST -> R.string.target_fat_below_least
                FatReason.CALORIES -> R.string.target_fat_given_up
            }
        About(stringResource(text, outlook.fat.toInt(), it.chosen.toInt()))
    }
}

@Composable
private fun Learning(state: LearningState) {
    Text(state.text(), style = MaterialTheme.typography.bodyLarge)
    when (state) {
        is LearningState.FewDays -> SegmentBar(state.counted.toInt(), state.needed.toInt())
        is LearningState.ShortWindow -> SegmentBar(state.days.toInt(), state.needed.toInt())
        else -> {}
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
