package de.hugin.app.ui.targets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.DayDoubt
import de.hugin.bridge.DayMark
import de.hugin.bridge.FoodDay
import de.hugin.bridge.TargetProposal
import java.time.LocalDate
import kotlin.math.abs

/** The target that this week's check proposes, to accept or not. */
@Composable
fun ProposalCard(core: Core, proposal: TargetProposal) {
    HuginCard {
        CardLabel(
            R.drawable.ic_flame,
            stringResource(if (proposal.isMean) R.string.proposal_mean else R.string.proposal),
        )
        FlowRow(
            Modifier.semantics(mergeDescendants = true) {},
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            Text(
                stringResource(R.string.food_kcal, proposal.kcal.toDouble()),
                Modifier.alignByBaseline(),
                style = MaterialTheme.typography.headlineSmall,
            )
            Text(
                stringResource(
                    if (proposal.change < 0) R.string.proposal_less else R.string.proposal_more,
                    abs(proposal.change).toDouble(),
                ),
                Modifier.alignByBaseline(),
                style = MaterialTheme.typography.bodyLarge,
            )
        }
        Text(
            stringResource(proposal.reason.text),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
        proposal.limit?.let {
            Text(
                stringResource(it.text),
                color = Palette.muted,
                style = MaterialTheme.typography.titleSmall,
            )
        }
        Answers(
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

/** Asks whether a day with little food is complete. The card opens the day. */
@Composable
fun DoubtCard(core: Core, doubt: DayDoubt, today: LocalDate, onOpen: () -> Unit) {
    fun answer(mark: DayMark) = core.send { it.markDay(doubt.day, mark, today) }
    HuginCard(onClick = onOpen) {
        Text(
            stringResource(R.string.doubt, doubt.day.long()),
            style = MaterialTheme.typography.titleMedium,
        )
        Text(
            stringResource(R.string.doubt_about, doubt.kcal),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
        Answers(
            stringResource(R.string.doubt_incomplete),
            onNo = { answer(DayMark.INCOMPLETE) },
            stringResource(R.string.doubt_complete),
            onYes = { answer(DayMark.COMPLETE) },
        )
    }
}

/** Two answers of the same size. */
@Composable
private fun Answers(no: String, onNo: () -> Unit, yes: String, onYes: () -> Unit) {
    Row(
        Modifier.height(IntrinsicSize.Min),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        val half = Modifier.weight(1f).fillMaxHeight().heightIn(min = Space.touchTarget)
        // Less than usual at the sides, for long words in large type.
        val padding = PaddingValues(horizontal = Space.gap, vertical = Space.tight)
        OutlinedButton(onNo, half, contentPadding = padding) {
            Text(no, textAlign = TextAlign.Center)
        }
        Button(onYes, half, contentPadding = padding) { Text(yes, textAlign = TextAlign.Center) }
    }
}

/** Marks a past day by hand: as incomplete, or as fasted when nothing is logged. */
@Composable
fun MarkCard(core: Core, log: FoodDay, day: LocalDate, today: LocalDate) {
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
