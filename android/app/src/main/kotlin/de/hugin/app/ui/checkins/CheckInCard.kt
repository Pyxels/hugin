package de.hugin.app.ui.checkins

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.GarminState
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.habits.circleInset
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.CheckInCard
import de.hugin.bridge.CheckInCardState
import java.time.LocalDate

/** The check-in that is due, on Today, or what a finished morning still waits for. */
@Composable
fun CheckInCard(
    core: Core,
    garmin: Garmin,
    garminState: GarminState,
    card: CheckInCard,
    today: LocalDate,
    onOpen: () -> Unit,
    onOpenPast: () -> Unit,
) {
    val onDismiss = { core.send { it.dismissCheckIn(card.day, card.part) } }
    when (val state = card.state) {
        is CheckInCardState.NotBegun -> DueCard(card, today, onOpen, onDismiss, onOpenPast)
        is CheckInCardState.Begun -> DueCard(card, today, onOpen, onDismiss, onOpenPast)
        is CheckInCardState.AwaitsNight ->
            HuginCard(
                onClick = onOpen,
                contentPadding =
                    PaddingValues(
                        start = Space.card,
                        top = Space.tight,
                        end = Space.tight,
                        bottom = Space.tight,
                    ),
            ) {
                NightMissing(core, garmin, garminState, today) { HideButton(onDismiss) }
            }
        is CheckInCardState.Signal ->
            HuginCard(
                onClick = onOpen,
                contentPadding =
                    PaddingValues(
                        start = Space.card,
                        top = Space.tight,
                        end = Space.card,
                        bottom = Space.card,
                    ),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CardLabel(
                        card.part.icon,
                        stringResource(card.part.title),
                        Modifier.weight(1f),
                    )
                    // The cross ends where the values do, not its touch target.
                    HideButton(onDismiss, Modifier.offset(x = circleInset(IconSize.small)))
                }
                SignalView(state.signal)
            }
    }
}

@Composable
private fun DueCard(
    card: CheckInCard,
    today: LocalDate,
    onOpen: () -> Unit,
    onDismiss: () -> Unit,
    onOpenPast: () -> Unit,
) {
    HuginCard(
        onClick = onOpen,
        contentPadding =
            PaddingValues(
                start = Space.card,
                top = Space.card,
                end = Space.card,
                bottom = Space.tight,
            ),
    ) {
        CardLabel(card.part.icon, stringResource(card.part.title))
        val isBegun = card.state is CheckInCardState.Begun
        Text(
            stringResource(if (isBegun) R.string.check_in_unfinished else card.part.question),
            style = MaterialTheme.typography.titleLarge,
        )
        // After midnight it is still about the day before.
        if (card.day != today) About(card.day.long())
        About(stringResource(if (isBegun) R.string.check_in_go_on else R.string.check_in_about))
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            TextButton(onDismiss, contentPadding = PaddingValues()) {
                Text(stringResource(R.string.check_in_dismiss))
            }
            TextButton(onOpenPast, contentPadding = PaddingValues()) {
                Text(stringResource(R.string.check_in_past))
            }
        }
    }
}

@Composable
private fun HideButton(onDismiss: () -> Unit, modifier: Modifier = Modifier) {
    IconButton(onDismiss, modifier.size(Space.touchTarget)) {
        Icon(
            painterResource(R.drawable.ic_close),
            stringResource(R.string.check_in_hide),
            Modifier.size(IconSize.small),
            tint = Palette.muted,
        )
    }
}
