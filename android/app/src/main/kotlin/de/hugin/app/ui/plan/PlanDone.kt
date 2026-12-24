package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.duration
import de.hugin.app.ui.health.icon
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanActivity
import de.hugin.bridge.PlanByHand
import de.hugin.bridge.PlanCorrection
import de.hugin.bridge.PlanEasyShare
import de.hugin.bridge.PlanGrowth
import de.hugin.bridge.PlanLoad
import de.hugin.bridge.PlanOutcome
import de.hugin.bridge.PlanWorkoutLinks
import de.hugin.bridge.PlanZones

/** 48 min, 8.1 km, 60 m up */
@Composable fun PlanActivity.sizes(): List<String> = sizes(minutes, distance, climb)

@Composable fun PlanActivity.title(): String = name ?: stringResource(R.string.activity)

/** What became of a workout, or nothing while there is nothing to say. */
@Composable
fun OutcomeLine(outcome: PlanOutcome) {
    if (outcome is PlanOutcome.Ahead || outcome is PlanOutcome.Unknown) return
    OutcomeText(outcome)
}

@Composable
private fun OutcomeText(outcome: PlanOutcome) {
    @DrawableRes val icon: Int
    val words: List<String>
    when (outcome) {
        is PlanOutcome.Ahead -> return
        is PlanOutcome.Waiting -> {
            icon = R.drawable.ic_timer
            words = listOf(stringResource(R.string.plan_outcome_waiting))
        }
        is PlanOutcome.Unknown -> {
            icon = R.drawable.ic_minus
            words = listOf(stringResource(R.string.plan_outcome_unknown))
        }
        is PlanOutcome.NotDone -> {
            icon = R.drawable.ic_close
            words = listOf(stringResource(R.string.plan_outcome_not_done))
        }
        is PlanOutcome.Skipped -> {
            icon = R.drawable.ic_minus
            words = listOf(stringResource(R.string.plan_outcome_skipped))
        }
        is PlanOutcome.Done -> {
            icon = R.drawable.ic_done
            words = outcome.words() + outcome.activity?.sizes().orEmpty()
        }
    }
    val isDone = outcome is PlanOutcome.Done
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = if (isDone) Palette.accent else Palette.muted,
        )
        Text(
            words.joinToString(" \u00B7 "),
            color = if (isDone) Palette.text else Palette.muted,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

@Composable
private fun PlanOutcome.Done.words(): List<String> =
    listOfNotNull(
            stringResource(R.string.plan_outcome_shorter).takeIf { isShorter },
            stringResource(R.string.plan_outcome_faster).takeIf { isFaster },
        )
        .ifEmpty {
            val word =
                if (activity == null) R.string.plan_outcome_marked else R.string.plan_key_done
            listOf(stringResource(word))
        }

/** An activity that completes no workout. */
@Composable
fun ExtraRow(activity: PlanActivity) {
    PlanRow(
        activity.sport.icon(),
        activity.title(),
        listOf(stringResource(R.string.plan_extra)) + activity.sizes(),
        note = null,
        onClick = null,
    )
}

/** Below the row of an indoor [activity], which has no climbing of its own. */
@Composable
fun ClimbButton(activity: PlanActivity, onOpen: () -> Unit) {
    if (!activity.takesClimb) return
    TextButton(
        onOpen,
        Modifier.padding(start = IconSize.mark + Space.gap).heightIn(min = Space.touchTarget),
        contentPadding = PaddingValues(),
    ) {
        Text(
            stringResource(
                if (activity.entered == null) R.string.plan_climb_enter
                else R.string.plan_climb_change
            )
        )
    }
}

/** What a colour of a bar stands for, with its number. */
@Composable
fun BarKey(color: Color, text: String) {
    Row(
        Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(ChartMark.marker).background(color, CircleShape))
        Text(text, style = MaterialTheme.typography.labelLarge)
    }
}

/** What the mark across a bar stands for. */
@Composable
fun MarkKey(text: String) {
    Row(
        Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(ChartMark.line).height(IconSize.inline).background(Palette.text))
        Caption(text)
    }
}

/** Whether the training grows too fast. */
@Composable
fun LoadCard(load: PlanLoad) {
    val (color, word) =
        when (load.growth) {
            PlanGrowth.STEADY -> Palette.signalGreen to R.string.plan_load_steady
            PlanGrowth.RISING -> Palette.signalAmber to R.string.plan_load_rising
            PlanGrowth.TOO_FAST -> Palette.signalRed to R.string.plan_load_too_fast
        }
    HuginCard(Modifier.fillMaxWidth()) {
        CardLabel(R.drawable.ic_pulse, stringResource(R.string.plan_load))
        StartAndEnd(
            end = {
                Text(
                    stringResource(R.string.plan_load_times, load.ratio),
                    Modifier.padding(start = Space.gap),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(IconSize.inline).background(color, CircleShape))
                Text(stringResource(word), style = MaterialTheme.typography.titleMedium)
            }
        }
        Caption(stringResource(R.string.plan_load_about))
    }
}

/** How much of the week's time on foot was easy. */
@Composable
fun EasyShareCard(share: PlanEasyShare) {
    HuginCard(Modifier.fillMaxWidth()) {
        StartAndEnd(
            end = {
                Text(
                    stringResource(R.string.plan_percent, share.easy.share * 100),
                    Modifier.padding(start = Space.gap),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        ) {
            CardLabel(R.drawable.ic_heart, stringResource(R.string.plan_easy_share))
        }
        SplitBar(
            listOf(
                share.easy.share to Palette.effortEasy,
                share.medium.share to Palette.effortMedium,
                share.hard.share to Palette.effortHard,
            ),
            ChartMark.barLarge,
            Modifier.padding(vertical = Space.tight),
            corner = Radius.barEnd,
            mark = share.goal,
        )
        Effort(R.string.plan_effort_easy, share.easy, Palette.effortEasy)
        Effort(R.string.plan_effort_medium, share.medium, Palette.effortMedium)
        Effort(R.string.plan_effort_hard, share.hard, Palette.effortHard)
        MarkKey(stringResource(R.string.plan_easy_goal, share.goal * 100))
    }
}

@Composable
private fun Effort(@StringRes name: Int, zones: PlanZones, color: Color) {
    Row(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(ChartMark.marker).background(color, CircleShape))
        Text(
            stringResource(name),
            Modifier.weight(1f),
            color = Palette.muted,
            style = MaterialTheme.typography.bodyMedium,
        )
        Text(duration(zones.minutes), style = MaterialTheme.typography.labelLarge)
    }
}

/** What completes the workout of a sheet, and how to put that right, which is written at once. */
@Composable
fun DoneFields(links: PlanWorkoutLinks, onCorrect: (PlanCorrection) -> Unit) {
    val outcome = links.outcome
    val byHand = links.byHand
    val isMarked = byHand is PlanByHand.Done
    val isSkipped = byHand is PlanByHand.Skipped
    val isAhead = outcome is PlanOutcome.Ahead
    val hasActions =
        links.canBeMarked ||
            isMarked ||
            isSkipped ||
            links.isCorrected ||
            links.choices.isNotEmpty()
    if (isAhead && !hasActions) return
    val done = (outcome as? PlanOutcome.Done)?.activity
    var isLinking by rememberSaveable { mutableStateOf(false) }
    Column {
        Label(stringResource(R.string.plan_what_was_done))
        OutcomeText(outcome)
        done?.let {
            val isLinked = (byHand as? PlanByHand.Activity)?.id == it.id
            val words =
                listOfNotNull(
                    it.title(),
                    it.day.shortWithWeekday(),
                    if (isLinked) stringResource(R.string.plan_linked) else null,
                    if (isMarked) stringResource(R.string.plan_outcome_marked) else null,
                )
            Caption(words.joinToString(" \u00B7 "))
        }
        FlowRow(
            // Each correction puts its opposite or the next one in its place.
            Modifier.ignoringTapsAfter(Triple(done?.id, byHand, links.canBeMarked), SETTLE_MILLIS),
            horizontalArrangement = Arrangement.spacedBy(Space.card),
        ) {
            if (links.canBeMarked && !isMarked) {
                Correct(R.string.plan_mark) { onCorrect(PlanCorrection.Mark) }
            }
            if (isSkipped) Correct(R.string.plan_relief_undo) { onCorrect(PlanCorrection.Unmark) }
            if (isMarked) Correct(R.string.plan_unmark) { onCorrect(PlanCorrection.Unmark) }
            if (links.choices.isNotEmpty()) {
                Correct(if (done == null) R.string.plan_link else R.string.plan_link_other) {
                    isLinking = !isLinking
                }
            }
            done?.let {
                Correct(R.string.plan_unlink) { onCorrect(PlanCorrection.Unlink(it.id)) }
            }
            if (links.isCorrected) {
                Correct(R.string.plan_match_again) { onCorrect(PlanCorrection.Automatic) }
            }
        }
        Appearing(isLinking && links.choices.isNotEmpty()) {
            links.choices.forEach { choice ->
                val activity = choice.activity
                PlanRow(
                    activity.sport.icon(),
                    activity.title(),
                    listOf(activity.day.shortWithWeekday()) + activity.sizes(),
                    note = if (choice.isTaken) stringResource(R.string.plan_link_taken) else null,
                    onClick = {
                        isLinking = false
                        onCorrect(PlanCorrection.Link(activity.id))
                    },
                )
            }
        }
    }
}

@Composable
private fun Correct(@StringRes text: Int, onClick: () -> Unit) {
    TextButton(
        onClick,
        Modifier.heightIn(min = Space.touchTarget),
        contentPadding = PaddingValues(),
    ) {
        Text(stringResource(text))
    }
}
