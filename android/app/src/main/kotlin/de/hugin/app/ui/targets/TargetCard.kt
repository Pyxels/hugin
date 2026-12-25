package de.hugin.app.ui.targets

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import de.hugin.app.R
import de.hugin.app.ui.checkins.question
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardTitle
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.SwitchRow
import de.hugin.app.ui.dayAndLongMonth
import de.hugin.app.ui.food.MacroGrams
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.FatReason
import de.hugin.bridge.TargetAnswer
import de.hugin.bridge.TargetCause
import de.hugin.bridge.TargetChange
import de.hugin.bridge.TargetChoice
import de.hugin.bridge.TargetOutlook
import de.hugin.bridge.TargetSum
import de.hugin.bridge.TargetsScreen
import java.time.LocalDate
import kotlin.math.abs

/** Where the rows of a [TargetCard] lead. */
class TargetLinks(
    val onChanges: () -> Unit,
    val onMacros: () -> Unit,
    val onHigherDays: () -> Unit,
    val onFloor: () -> Unit,
    val onBurned: () -> Unit,
    val onWeighIns: () -> Unit,
)

/** What is burned, less for the goal, is to eat, and all that can be set about it. */
@Composable
fun TargetCard(
    sum: TargetSum,
    targets: TargetsScreen.Targets,
    today: LocalDate,
    onFollow: (Boolean) -> Unit,
    links: TargetLinks,
) {
    val choice = targets.choice
    val outlook = targets.outlook
    HuginCard {
        CardTitle(
            stringResource(R.string.target_card),
            stringResource(R.string.target_mean).takeIf { choice.higherDays.isNotEmpty() },
        )
        Sum(sum)
        Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
            About(sum.reason(today))
            About(targets.learning.text())
            sum.limit?.let { About(stringResource(it.text)) }
            if (targets.isGoalNew) About(stringResource(R.string.expenditure_water))
        }
        Macros(outlook)
        Column {
            NextRow(
                stringResource(R.string.target_changes),
                sum.latest?.inShort(today),
                links.onChanges,
            )
            NextRow(
                stringResource(R.string.target_macros),
                stringResource(
                    R.string.target_macros_value,
                    choice.proteinPerKg.short(),
                    choice.fatPercent.toString(),
                ),
                links.onMacros,
            )
            HorizontalDivider(color = Palette.track)
            SwitchRow(
                stringResource(R.string.training_follows),
                stringResource(R.string.training_follows_about),
                targets.followsTraining,
                onFollow,
            )
            NextRow(
                stringResource(R.string.target_higher),
                choice.higherText(outlook),
                links.onHigherDays,
            )
            NextRow(
                stringResource(R.string.target_floor),
                stringResource(R.string.food_kcal, choice.floor.toDouble()),
                links.onFloor,
            )
            NextRow(
                stringResource(R.string.targets_burned),
                stringResource(R.string.food_kcal, targets.expenditure.kcal),
                links.onBurned,
            )
            NextRow(stringResource(R.string.weigh_ins), null, links.onWeighIns)
        }
    }
}

@Composable
private fun NextRow(name: String, value: String?, onClick: () -> Unit) {
    HorizontalDivider(color = Palette.track)
    ValueRow(name, value, onClick)
}

/** Around a card with nothing but rows, which have room of their own. */
val RowsPadding = PaddingValues(horizontal = Space.card, vertical = Space.tight)

/** Leads to where the [value] is changed or explained. It stands below where there is no room. */
@Composable
fun ValueRow(name: String, value: String?, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val text = @Composable { Text(name, style = MaterialTheme.typography.bodyLarge) }
        if (isLargeFont()) {
            Column(Modifier.weight(1f)) {
                text()
                value?.let { Caption(it) }
            }
        } else {
            StartAndEnd(Modifier.weight(1f), end = { value?.let { Caption(it) } }) { text() }
        }
        Chevron()
    }
}

/** 2,550 you burn, less 440 for the goal, is 2,110 to eat: below each other in large type. */
@Composable
private fun Sum(sum: TargetSum) {
    val hasGoal = sum.forGoal != 0
    val word =
        stringResource(if (sum.forGoal < 0) R.string.target_sum_less else R.string.target_sum_more)
    val isWord = stringResource(R.string.target_sum_is)
    val burned =
        @Composable { modifier: Modifier ->
            Part(sum.burned.toDouble(), stringResource(R.string.target_sum_burned), modifier)
        }
    val goal =
        @Composable { modifier: Modifier ->
            Part(abs(sum.forGoal).toDouble(), stringResource(R.string.target_sum_goal), modifier)
        }
    val eat =
        @Composable { modifier: Modifier ->
            Part(
                sum.kcal.toDouble(),
                stringResource(R.string.target_sum_eat),
                modifier
                    .background(Palette.ground, MaterialTheme.shapes.small)
                    .padding(
                        horizontal = if (isLargeFont()) Space.gap else 0.dp,
                        vertical = Space.tight,
                    ),
            )
        }
    if (isLargeFont()) {
        Column(Modifier.semantics(mergeDescendants = true) {}) {
            burned(Modifier.fillMaxWidth())
            if (hasGoal) {
                Caption(word)
                goal(Modifier.fillMaxWidth())
            }
            Caption(isWord)
            eat(Modifier.fillMaxWidth())
        }
    } else {
        Row(
            Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
            horizontalArrangement = Arrangement.spacedBy(ChartMark.dotGap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            burned(Modifier.weight(1f))
            if (hasGoal) {
                Caption(word)
                goal(Modifier.weight(1f))
            }
            Caption(isWord)
            eat(Modifier.weight(1f))
        }
    }
}

@Composable
private fun Part(kcal: Double, about: String, modifier: Modifier) {
    if (isLargeFont()) {
        FlowRow(modifier, horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            Text(
                stringResource(R.string.food_kcal_number, kcal),
                Modifier.alignByBaseline(),
                style = MaterialTheme.typography.titleLarge,
            )
            Caption(about, Modifier.alignByBaseline())
        }
        return
    }
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Text(
            stringResource(R.string.food_kcal_number, kcal),
            style = MaterialTheme.typography.titleLarge,
        )
        Caption(about, textAlign = TextAlign.Center)
    }
}

/** What made this target last. */
@Composable
private fun TargetSum.reason(today: LocalDate): String =
    when (val since = since) {
        is TargetChange.Asked ->
            stringResource(
                R.string.target_since_question,
                changeText(since.question.change),
                since.question.day.dayAndLongMonth(today),
                stringResource(since.question.reason.text),
            )
        is TargetChange.Set ->
            when (since.cause) {
                TargetCause.Goal ->
                    stringResource(R.string.target_since_goal, since.day.dayAndLongMonth(today))
                TargetCause.Typed ->
                    stringResource(R.string.target_since_typed, since.day.dayAndLongMonth(today))
                is TargetCause.First,
                TargetCause.Unknown -> stringResource(origin.text)
            }
        null -> stringResource(origin.text)
    }

/** 22 February, 110 less */
@Composable
private fun TargetChange.inShort(today: LocalDate): String {
    val (day, text) =
        when (this) {
            is TargetChange.Asked ->
                question.day to
                    when (question.answer) {
                        TargetAnswer.ACCEPTED -> changeText(question.change)
                        TargetAnswer.KEPT ->
                            stringResource(
                                R.string.target_change_kept,
                                question.kcalBefore.toDouble(),
                            )
                        null -> stringResource(R.string.target_change_open)
                    }
            is TargetChange.Set ->
                day to
                    if (cause is TargetCause.First) stringResource(R.string.target_change_first)
                    else changeText(change)
        }
    return stringResource(R.string.target_change_on, day.dayAndLongMonth(today), text)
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
