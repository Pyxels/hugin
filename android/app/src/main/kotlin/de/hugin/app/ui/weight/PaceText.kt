package de.hugin.app.ui.weight

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.QuietButton
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PaceDirection
import de.hugin.bridge.PaceState
import de.hugin.bridge.PaceVerdict
import de.hugin.bridge.WeightPace
import kotlin.math.abs

/** Losing 0.25 kg a week */
@Composable
fun PaceState.text(): String =
    when (this) {
        is PaceState.Known ->
            when (direction) {
                PaceDirection.LOSING -> stringResource(R.string.pace_losing, abs(kg).short())
                PaceDirection.HOLDING -> stringResource(R.string.pace_holding)
                PaceDirection.GAINING -> stringResource(R.string.pace_gaining, abs(kg).short())
            }
        is PaceState.Early -> stringResource(R.string.pace_none)
        PaceState.Paused -> stringResource(R.string.pace_paused)
    }

/** Goal 0.4 kg, or when there will be a pace. Null for nothing to say. */
@Composable
fun WeightPace.about(): String? {
    val state = state
    if (state is PaceState.Early) {
        return stringResource(
            R.string.pace_early,
            state.needed.toString(),
            state.days.toString(),
        )
    }
    val goal = goalKg ?: return null
    return if (goal == 0.0) stringResource(R.string.pace_goal_hold)
    else stringResource(R.string.pace_goal, abs(goal).short())
}

@Composable
fun PaceVerdict.text(): String =
    stringResource(
        when (this) {
            PaceVerdict.AS_PLANNED -> R.string.pace_as_planned
            PaceVerdict.SLOWER -> R.string.pace_slower
            PaceVerdict.FASTER -> R.string.pace_faster
            PaceVerdict.AWAY -> R.string.pace_away
        }
    )

/** The pace on Food, which leads to Food and weight, and to the scale after a long pause. */
@Composable
fun PaceCard(pace: WeightPace, hasGoal: Boolean, onOpen: () -> Unit, onLogWeight: () -> Unit) {
    val isLarge = isLargeFont()
    val setGoal =
        @Composable { modifier: Modifier ->
            QuietButton(stringResource(R.string.target_set_goal), onOpen, modifier)
        }
    HuginCard(onClick = onOpen) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painterResource(R.drawable.ic_weight),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = Palette.muted,
            )
            StartAndEnd(
                Modifier.weight(1f),
                end = {
                    if (hasGoal) Chevron()
                    else if (!isLarge) setGoal(Modifier.padding(start = Space.tight))
                },
            ) {
                Text(pace.state.text(), style = MaterialTheme.typography.bodyLarge)
                val about =
                    if (hasGoal || pace.state !is PaceState.Known) pace.about()
                    else stringResource(R.string.pace_without_goal)
                about?.let { Caption(it) }
            }
        }
        if (!hasGoal && isLarge) setGoal(Modifier)
        if (pace.state == PaceState.Paused) LogWeight(onLogWeight)
    }
}

@Composable
fun LogWeight(onClick: () -> Unit) = QuietButton(stringResource(R.string.weight_log), onClick)
