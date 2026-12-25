package de.hugin.app.ui.targets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.checkins.answer
import de.hugin.app.ui.checkins.question
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardTitle
import de.hugin.app.ui.components.ChartDays
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LineChart
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.dayAndLongMonth
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.ExpenditureOrigin
import de.hugin.bridge.TargetAnswer
import de.hugin.bridge.TargetCause
import de.hugin.bridge.TargetChange
import de.hugin.bridge.TargetQuestion
import de.hugin.bridge.TargetsScreen
import java.time.LocalDate
import kotlin.math.abs

/** The questions of the Mondays with their answers and all other targets, the latest first. */
@Composable
fun TargetChangesScreen(core: Core, today: LocalDate, onBack: () -> Unit) {
    val changes = core.query(today) { it.targetChanges(today) }?.value
    val targets = core.query(today) { it.targetsScreen(today) }?.value
    Scaffold { padding ->
        if (changes == null || targets == null) return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(stringResource(R.string.target_changes_title), onBack)
            HuginCard {
                changes.forEachIndexed { index, change ->
                    if (index > 0) HorizontalDivider(color = Palette.track)
                    when (change) {
                        is TargetChange.Asked -> Asked(change.question, today)
                        is TargetChange.Set -> Set(change, today)
                    }
                }
            }
            About(stringResource(R.string.target_changes_training))
            if (targets is TargetsScreen.Targets) Burned(targets, today)
        }
    }
}

@Composable
private fun Asked(question: TargetQuestion, today: LocalDate) {
    Head(question.kcal, question.change, question.day, today)
    QuestionNumbers(question)
    question.limit?.let { About(stringResource(it.text)) }
    Text(
        when (question.answer) {
            TargetAnswer.ACCEPTED -> stringResource(R.string.target_accepted)
            TargetAnswer.KEPT ->
                stringResource(R.string.target_kept, question.kcalBefore.toDouble())
            null -> stringResource(R.string.target_not_answered)
        },
        style = MaterialTheme.typography.labelLarge,
    )
}

@Composable
private fun Set(change: TargetChange.Set, today: LocalDate) {
    Head(change.kcal, change.change, change.day, today)
    val cause =
        when (val cause = change.cause) {
            is TargetCause.First ->
                stringResource(
                    when (cause.origin) {
                        ExpenditureOrigin.GARMIN -> R.string.target_first_garmin
                        ExpenditureOrigin.TYPED -> R.string.target_first_typed
                        ExpenditureOrigin.LEARNED -> R.string.target_first_learned
                    }
                )
            TargetCause.Goal -> stringResource(R.string.target_cause_goal)
            TargetCause.Typed -> stringResource(R.string.target_cause_typed)
            // Its numbers are not for sure.
            TargetCause.Unknown -> return
        }
    val sum =
        if (change.forGoal == 0) {
            stringResource(R.string.target_burn_hold, change.burned.toDouble())
        } else {
            stringResource(
                if (change.forGoal < 0) R.string.target_burn_less else R.string.target_burn_more,
                change.burned.toDouble(),
                abs(change.forGoal).toDouble(),
            )
        }
    About("$cause $sum")
    change.limit?.let { About(stringResource(it.text)) }
}

/** 2,000 kcal, 110 less, and the day at the end, or below in large type */
@Composable
private fun Head(kcal: UInt, change: Int, day: LocalDate, today: LocalDate) {
    val on = day.dayAndLongMonth(today)
    if (isLargeFont()) {
        Column {
            NewTarget(kcal, change)
            Caption(on)
        }
    } else {
        StartAndEnd(Modifier.fillMaxWidth(), end = { Caption(on) }) { NewTarget(kcal, change) }
    }
}

/** How what is burned was learned over time. */
@Composable
private fun Burned(targets: TargetsScreen.Targets, today: LocalDate) {
    val course = targets.course
    if (course.start == today) return
    HuginCard {
        CardTitle(
            stringResource(R.string.targets_burned),
            stringResource(R.string.food_kcal, targets.expenditure.kcal),
        )
        About(stringResource(targets.expenditure.origin.text))
        val values = course.line.values
        val fromTo =
            stringResource(
                R.string.chart_from_to,
                stringResource(R.string.food_kcal, values.first()),
                stringResource(R.string.food_kcal, values.last()),
            )
        LineChart(
            course.line,
            emptyList(),
            Modifier.semantics { contentDescription = fromTo },
            label = Double::short,
        )
        ChartDays(course.start, today)
    }
}
