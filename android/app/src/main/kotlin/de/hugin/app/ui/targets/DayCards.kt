package de.hugin.app.ui.targets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.long
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.DayDoubt
import de.hugin.bridge.DayMark
import de.hugin.bridge.FoodScreen
import de.hugin.bridge.TargetProposal
import de.hugin.bridge.TargetQuestion
import java.time.LocalDate
import kotlin.math.abs

/**
 * The target that this week's check proposes, to accept or not, with the [numbers] that lead to it.
 * They are null if days before it were changed since.
 */
@Composable
fun ProposalCard(core: Core, proposal: TargetProposal, numbers: TargetQuestion?) {
    HuginCard {
        CardLabel(
            R.drawable.ic_flame,
            stringResource(if (proposal.isMean) R.string.proposal_mean else R.string.proposal),
        )
        NewTarget(proposal.kcal, proposal.change)
        if (numbers == null) About(stringResource(proposal.reason.text))
        else QuestionNumbers(numbers)
        proposal.limit?.let { About(stringResource(it.text)) }
        TwoButtons(
            stringResource(
                if (proposal.isMean) R.string.proposal_keep_mean else R.string.proposal_keep,
                proposal.kcalBefore.toDouble(),
            ),
            onNo = { core.send { it.keepTarget(proposal.day) } },
            stringResource(R.string.proposal_accept),
            onYes = { core.send { it.acceptTarget(proposal.day) } },
        )
    }
}

/** 2,000 kcal, 110 less */
@Composable
fun NewTarget(kcal: UInt, change: Int) {
    FlowRow(
        Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        Text(
            stringResource(R.string.food_kcal, kcal.toDouble()),
            Modifier.alignByBaseline(),
            style = MaterialTheme.typography.headlineSmall,
        )
        if (change != 0) {
            Text(
                stringResource(
                    if (change < 0) R.string.proposal_less else R.string.proposal_more,
                    abs(change).toDouble(),
                ),
                Modifier.alignByBaseline(),
                style = MaterialTheme.typography.bodyLarge,
            )
        }
    }
}

/** What was eaten, lost and burned, and how that leads to the target. */
@Composable
fun QuestionNumbers(numbers: TargetQuestion) {
    val kg = numbers.weeklyKg
    val goal = numbers.goalKg
    val columns =
        listOf<@Composable (Modifier) -> Unit>(
            {
                Number(
                    stringResource(R.string.food_kcal_number, numbers.eaten.toDouble()),
                    stringResource(R.string.food_kcal_unit),
                    stringResource(R.string.question_eaten),
                    it,
                )
            },
            {
                Number(
                    abs(kg).short(),
                    stringResource(R.string.weight_unit),
                    stringResource(
                        if (kg > 0) R.string.question_gained else R.string.question_lost,
                        if (goal == 0.0) stringResource(R.string.question_goal_hold)
                        else stringResource(R.string.question_goal, abs(goal).short()),
                    ),
                    it,
                )
            },
            {
                Number(
                    stringResource(R.string.food_kcal_number, numbers.burned.toDouble()),
                    stringResource(R.string.food_kcal_unit),
                    stringResource(R.string.question_burned, numbers.burnedBefore.toDouble()),
                    it,
                )
            },
        )
    if (isLargeFont()) columns.forEach { it(Modifier) }
    else {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            columns.forEach { it(Modifier.weight(1f)) }
        }
    }
    val days =
        stringResource(
            R.string.question_days,
            numbers.counted.toString(),
            numbers.days.toString(),
        )
    val sum =
        when {
            // A limit leads to another target than the sum.
            numbers.limit != null -> null
            numbers.forGoal == 0 ->
                stringResource(R.string.question_sum_hold, numbers.kcal.toDouble())
            else ->
                stringResource(
                    if (numbers.forGoal < 0) R.string.question_sum_less
                    else R.string.question_sum_more,
                    abs(numbers.forGoal).toDouble(),
                    numbers.kcal.toDouble(),
                )
        }
    Caption(listOfNotNull(days, sum).joinToString(" "))
}

@Composable
private fun Number(value: String, unit: String, about: String, modifier: Modifier) {
    Column(modifier.semantics(mergeDescendants = true) {}) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(ChartMark.dotGap)) {
            Text(value, Modifier.alignByBaseline(), style = MaterialTheme.typography.titleMedium)
            Text(unit, Modifier.alignByBaseline(), style = MaterialTheme.typography.bodySmall)
        }
        Caption(about)
    }
}

/** Asks whether a day with little food is complete. */
@Composable
fun DoubtCard(core: Core, doubt: DayDoubt, today: LocalDate) {
    fun answer(mark: DayMark) = core.send { it.markDay(doubt.day, mark, today) }
    HuginCard {
        Text(
            stringResource(R.string.doubt, doubt.day.long()),
            style = MaterialTheme.typography.titleMedium,
        )
        Text(
            stringResource(R.string.doubt_about, doubt.kcal),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
        TwoButtons(
            stringResource(R.string.doubt_incomplete),
            onNo = { answer(DayMark.INCOMPLETE) },
            stringResource(R.string.doubt_complete),
            onYes = { answer(DayMark.COMPLETE) },
        )
    }
}

/** Marks a past day by hand: as incomplete, or as fasted when nothing is logged. */
@Composable
fun MarkCard(core: Core, log: FoodScreen, day: LocalDate, today: LocalDate) {
    val isEmpty = log.meals.all { it.entries.isEmpty() }
    val mark = if (isEmpty) DayMark.FASTED else DayMark.INCOMPLETE
    HuginCard {
        SwitchRow(
            stringResource(if (isEmpty) R.string.mark_fasted else R.string.mark_incomplete),
            stringResource(
                if (isEmpty) R.string.mark_fasted_about else R.string.mark_incomplete_about
            ),
            isOn = log.mark == mark,
            onChange = { isOn ->
                core.send { it.markDay(day, if (isOn) mark else DayMark.COMPLETE, today) }
            },
        )
    }
}
