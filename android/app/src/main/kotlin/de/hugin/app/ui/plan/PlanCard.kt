package de.hugin.app.ui.plan

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanCard
import de.hugin.bridge.PlanEasierDay
import de.hugin.bridge.PlanRace
import java.time.LocalDate

/**
 * Today's workouts with what makes them [easier], or the next ones, the next race, and whether the
 * load rises too fast. Without a [plan] it offers to make one.
 */
@Composable
fun PlanCard(
    core: Core,
    plan: PlanCard?,
    easier: PlanEasierDay,
    today: LocalDate,
    onOpen: () -> Unit,
    onStart: () -> Unit,
    onImport: () -> Unit,
    coach: CoachEntry,
) {
    if (plan == null) {
        NoPlanCard(onStart, onImport, onOpenCoach = { coach.onOpen(false) })
        return
    }
    // The second of a double tap must reach neither another button nor the card.
    HuginCard(Modifier.ignoringTapsAfter(easier, SETTLE_MILLIS), onOpen) {
        val day = plan.workouts.firstOrNull()?.workout?.draft?.day
        StartAndEnd(
            end = {
                day?.let {
                    Text(
                        it.namedAhead(today),
                        Modifier.padding(start = Space.gap),
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }
        ) {
            CardLabel(R.drawable.ic_run, stringResource(R.string.plan))
        }
        if (plan.workouts.isEmpty()) NoneText(stringResource(R.string.plan_none_ahead))
        Column {
            plan.workouts.forEach { (workout, outcome) ->
                WorkoutRow(workout, outcome)
                easier.workouts
                    .find { it.workout.id == workout.id }
                    ?.let { EasierButtons(core, it) }
            }
        }
        if (easier.isRaceAtRisk) RaceCare()
        plan.race?.let { Race(it, today) }
        plan.tooFast?.let { TooFast(it) }
        CoachLine(coach)
    }
}

/** The way to the coach, and whether it asks to review the week. */
class CoachEntry(
    val isReviewDue: Boolean,
    val onOpen: (isReview: Boolean) -> Unit,
    val onDismiss: () -> Unit,
)

@Composable
private fun CoachLine(coach: CoachEntry) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f)
                .clip(MaterialTheme.shapes.small)
                .clickable(role = Role.Button) { coach.onOpen(coach.isReviewDue) }
                .heightIn(min = Space.touchTarget),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RowIcon(R.drawable.ic_coach)
            Text(
                stringResource(
                    if (coach.isReviewDue) R.string.coach_review else R.string.coach_ask
                ),
                color = Palette.accent,
                style = MaterialTheme.typography.labelLarge,
            )
        }
        if (coach.isReviewDue) {
            IconButton(coach.onDismiss) {
                Icon(
                    painterResource(R.drawable.ic_close),
                    stringResource(R.string.coach_review_dismiss),
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
            }
        }
    }
}

@Composable
private fun TooFast(ratio: Double) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(IconSize.mark), contentAlignment = Alignment.Center) {
            Box(Modifier.size(IconSize.inline).background(Palette.signalRed, CircleShape))
        }
        Column(Modifier.weight(1f)) {
            Text(
                stringResource(R.string.plan_load_warning),
                style = MaterialTheme.typography.bodyLarge,
            )
            Caption(stringResource(R.string.plan_load_advice, ratio))
        }
    }
}

@Composable
private fun Race(race: PlanRace, today: LocalDate) {
    val days = race.daysLeft.toInt()
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RowIcon(R.drawable.ic_trophy)
        StartAndEnd(
            Modifier.weight(1f),
            end = {
                Text(
                    when {
                        days > 0 -> pluralStringResource(R.plurals.plan_race_in, days, days)
                        race.firstDay == today -> stringResource(R.string.tab_today)
                        else -> stringResource(R.string.plan_race_now)
                    },
                    Modifier.padding(start = Space.gap),
                    style = MaterialTheme.typography.labelLarge,
                )
            },
        ) {
            Text(race.name, Modifier.fillMaxWidth(), style = MaterialTheme.typography.bodyLarge)
        }
    }
}
