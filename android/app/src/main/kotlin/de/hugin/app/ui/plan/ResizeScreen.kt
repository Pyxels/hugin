package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.StepButton
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.text
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanPartState
import de.hugin.bridge.PlanPicture
import de.hugin.bridge.PlanWeekSize
import de.hugin.bridge.PlanWorkoutKind
import de.hugin.bridge.stepPlanNumber
import java.time.LocalDate

/** What a size proposes for the week, to be changed in steps before it is saved. */
@Composable
fun ResizeScreen(
    core: Core,
    monday: LocalDate,
    size: PlanWeekSize,
    today: LocalDate,
    actions: TrainingActions,
) {
    // Null is what the core proposes.
    var minutes by rememberSaveable { mutableStateOf<Int?>(null) }
    var error by remember { mutableStateOf<BridgeException?>(null) }
    val change = PlanChange.ResizeWeek(monday, size, minutes?.toUInt())
    val preview =
        core.query(monday, size, minutes, today) { it.tryPlanChange(change, today) }?.value
    val isThisWeek = today in monday..monday.plusDays(6)
    val title =
        stringResource(
            when (size) {
                PlanWeekSize.LESS ->
                    if (isThisWeek) R.string.plan_less_this_week else R.string.plan_less_time
                PlanWeekSize.EASIER -> R.string.plan_ease_week
                PlanWeekSize.EASY -> R.string.plan_easy_week
                PlanWeekSize.BIG -> R.string.plan_big_week
            }
        )
    val goal = preview?.weeks?.find { it.monday == monday }?.after?.draft?.minutes
    val name =
        listOfNotNull(title, goal?.let { PlanNumber.WEEK_MINUTES.valueText(it) }).joinToString()
    PlanPage(
        title,
        actions.onBack,
        isForm = true,
        bottom = {
            TwoButtons(
                stringResource(R.string.cancel),
                actions.onBack,
                stringResource(R.string.save),
                {
                    preview?.let {
                        actions.changes.save(
                            change,
                            name,
                            it,
                            onError = { e -> error = e },
                            onDone = { actions.onShowDay(dayToShow(monday, today)) },
                        )
                    }
                },
                enabled = preview != null && !actions.changes.isWriting,
            )
        },
    ) {
        if (preview == null) return@PlanPage
        HuginCard {
            if (preview.pictures.isEmpty()) NoneText(stringResource(R.string.plan_nothing_changes))
            else {
                WeekPicture(preview, today)
                if (size != PlanWeekSize.BIG)
                    preview.pictures.first().kept(today)?.let { FactRow(R.drawable.ic_check, it) }
            }
        }
        if (goal != null) {
            Steps(goal, isThisWeek) {
                minutes = it.toInt()
                error = null
            }
        }
        error?.let { ErrorText(it.text()) }
    }
}

/** Hard run and strength stay as they are. Null when everything to come changes. */
@Composable
private fun PlanPicture.kept(today: LocalDate): String? {
    val parts =
        before
            .zip(after)
            .filter { (old, new) -> old.day >= today && old.parts == new.parts }
            .flatMap { (_, new) -> new.parts }
            .filter { it.state == PlanPartState.PLANNED && it.kind != PlanWorkoutKind.REST }
    val names = parts.map { stringResource(workoutTitle(it.kind, it.isHard, it.isLong)) }.distinct()
    if (names.isEmpty()) return null
    val text =
        if (names.size == 1) names.first()
        else {
            val others = listOf(names.first()) + names.drop(1).map { it.inside() }
            stringResource(R.string.plan_and, others.dropLast(1).joinToString(), others.last())
        }
    return pluralStringResource(R.plurals.plan_stay_as_they_are, names.size, text)
}

@Composable
private fun Steps(minutes: UInt, isThisWeek: Boolean, onChange: (UInt) -> Unit) {
    val number = PlanNumber.WEEK_MINUTES
    val name = stringResource(number.label)
    HuginCard {
        Text(
            stringResource(R.string.plan_how_much_time),
            Modifier.fillMaxWidth(),
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.titleMedium,
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            val less = stepPlanNumber(number, minutes, up = false)
            val more = stepPlanNumber(number, minutes, up = true)
            StepButton(
                R.drawable.ic_minus,
                stringResource(R.string.step_less, name),
                less != null,
            ) {
                less?.let(onChange)
            }
            Column(
                Modifier.weight(1f),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(number.valueText(minutes), style = MaterialTheme.typography.displaySmall)
                Caption(
                    stringResource(
                        if (isThisWeek) R.string.plan_on_foot_this_week
                        else R.string.plan_on_foot_that_week
                    )
                )
            }
            StepButton(
                R.drawable.ic_plus,
                stringResource(R.string.step_more, name),
                more != null,
            ) {
                more?.let(onChange)
            }
        }
    }
}
