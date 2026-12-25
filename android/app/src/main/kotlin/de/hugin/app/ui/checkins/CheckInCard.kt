package de.hugin.app.ui.checkins

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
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
import de.hugin.bridge.CheckInPart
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
    onRate: (Int) -> Unit,
    onHurt: () -> Unit,
    onOpenPast: () -> Unit,
    onDismiss: () -> Unit,
) {
    when (val state = card.state) {
        is CheckInCardState.NotBegun,
        is CheckInCardState.Begun ->
            DueCard(card, today, onOpen, onRate, onHurt, onDismiss, onOpenPast)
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
                        bottom = Space.tight,
                    ),
            ) {
                SignalRow(state.signal.level, state.signal.reasons()) {
                    // The cross ends where the values do, not its touch target.
                    HideButton(onDismiss, Modifier.offset(x = circleInset(IconSize.small)))
                }
            }
    }
}

/** Takes the first answer itself. Once that is given it only leads on. */
@Composable
private fun DueCard(
    card: CheckInCard,
    today: LocalDate,
    onOpen: () -> Unit,
    onRate: (Int) -> Unit,
    onHurt: () -> Unit,
    onDismiss: () -> Unit,
    onOpenPast: () -> Unit,
) {
    HuginCard(
        onClick = onOpen.takeUnless { card.isRatingOpen },
        contentPadding =
            PaddingValues(
                start = Space.card,
                top = Space.card,
                end = Space.card,
                bottom = Space.tight,
            ),
    ) {
        CardLabel(card.part.icon, stringResource(card.part.title))
        Text(
            stringResource(
                if (card.isRatingOpen) card.part.question else R.string.check_in_unfinished
            ),
            style = MaterialTheme.typography.titleLarge,
        )
        // After midnight it is still about the day before.
        if (card.day != today) About(card.day.long())
        if (card.isRatingOpen) {
            RatingAnswers(rating = null, onRate)
            if (card.part == CheckInPart.MORNING) HurtButton(card.hurts, onHurt)
        } else {
            About(stringResource(R.string.check_in_go_on))
        }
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
