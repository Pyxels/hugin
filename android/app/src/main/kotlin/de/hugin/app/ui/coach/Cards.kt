package de.hugin.app.ui.coach

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import de.hugin.app.Coach
import de.hugin.app.Decisions
import de.hugin.app.R
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DISABLED_ALPHA
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.food.Line as Message
import de.hugin.app.ui.plan.CircleIcon
import de.hugin.app.ui.plan.DOT
import de.hugin.app.ui.plan.WeekPicture
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.CoachCard
import de.hugin.bridge.CoachCardState
import de.hugin.bridge.CoachChange
import de.hugin.bridge.Hugin
import java.time.LocalDate
import java.time.LocalDateTime

/** Those on the card or proposal with this [id]. */
@Composable
fun rememberDecisions(coach: Coach, id: String): Decisions {
    val decisions = remember(coach, id) { coach.decisions(id) }
    DisposableEffect(coach, id) { onDispose { coach.left(id) } }
    return decisions
}

@Composable
fun DeclineOrAccept(decisions: Decisions, decline: (Hugin) -> Unit, accept: (Hugin) -> Unit) {
    TwoButtons(
        stringResource(R.string.coach_decline),
        { decisions.decide(decline) },
        stringResource(R.string.coach_accept),
        { decisions.decide(accept) },
        Modifier.padding(top = Space.gap),
        enabled = !decisions.isWriting,
    )
}

/** Changes the coach proposes, or what became of them. */
@Composable
fun ChangeCard(coach: Coach, card: CoachCard, today: LocalDate) {
    val decisions = rememberDecisions(coach, card.id)
    val state = card.state
    val counts = state is CoachCardState.Open || state is CoachCardState.Accepted
    // A second tap must not accept what the card shows only since the first.
    HuginCard(Modifier.ignoringTapsAfter(state to card.seen, SETTLE_MILLIS)) {
        Text(card.reason, style = MaterialTheme.typography.bodyLarge)
        val change = card.change
        val color = if (counts) Palette.text else Palette.muted
        val rows = change.rows(today)
        when (change) {
            is CoachChange.Unreadable -> Message(stringResource(R.string.coach_card_unreadable))
            is CoachChange.Goal -> {}
            is CoachChange.Plan -> {
                Column(
                    Modifier.padding(top = Space.tight).alpha(if (counts) 1f else DISABLED_ALPHA)
                ) {
                    WeekPicture(change.preview, today)
                }
                val weeks = change.preview.pictures.size
                if (weeks > 1) {
                    Caption(pluralStringResource(R.plurals.plan_weeks_change, weeks, weeks))
                }
            }
        }
        rows.first.forEach { ChangeRow(it, color) }
        // The state says it too.
        decisions.error
            ?.takeUnless { it is BridgeException.CoachCardOutdated }
            ?.let { Message(it.text(), isError = true) }
        when (state) {
            is CoachCardState.Open ->
                DeclineOrAccept(
                    decisions,
                    decline = { it.declineCoachCard(card.id) },
                    accept = { it.acceptCoachCard(card.id, card.seen, LocalDateTime.now()) },
                )
            is CoachCardState.Outdated ->
                State(R.drawable.ic_pause, R.string.coach_card_no_longer_fits, Palette.text)
            is CoachCardState.Accepted -> {
                if (state.canBeTakenBack) {
                    StartAndEnd(Modifier.fillMaxWidth(), end = { TakeBack(decisions, card.id) }) {
                        Accepted()
                    }
                } else {
                    Accepted()
                    Caption(stringResource(R.string.coach_card_stays))
                }
            }
            is CoachCardState.Declined ->
                State(R.drawable.ic_close, R.string.coach_declined, Palette.muted)
            is CoachCardState.TakenBack ->
                State(R.drawable.ic_back, R.string.coach_card_taken_back, Palette.muted)
        }
        Details(rows.second, color)
    }
}

@Composable
private fun Accepted() = State(R.drawable.ic_check, R.string.coach_card_accepted, Palette.accent)

@Composable
private fun State(@DrawableRes icon: Int, @StringRes text: Int, color: Color) {
    Row(
        Modifier.padding(top = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(painterResource(icon), contentDescription = null, Modifier.size(IconSize.small), color)
        Message(stringResource(text))
    }
}

@Composable
private fun TakeBack(decisions: Decisions, id: String) {
    var isAsking by rememberSaveable { mutableStateOf(false) }
    OutlinedButton(
        { isAsking = true },
        Modifier.heightIn(min = Space.touchTarget),
        enabled = !decisions.isWriting,
    ) {
        Text(stringResource(R.string.coach_card_take_back))
    }
    if (isAsking) {
        DeleteDialog(
            stringResource(R.string.coach_card_take_back_question),
            onDelete = { decisions.decide { it.takeBackCoachCard(id, LocalDateTime.now()) } },
            onClose = { isAsking = false },
            action = stringResource(R.string.coach_card_take_back),
        )
    }
}

/** What the picture does not say at a glance, once it is opened. */
@Composable
private fun Details(rows: List<CardRow>, color: Color) {
    if (rows.isEmpty()) return
    var isOpen by rememberSaveable { mutableStateOf(false) }
    Column {
        TextButton({ isOpen = !isOpen }, contentPadding = PaddingValues()) {
            Text(
                stringResource(
                    if (isOpen) R.string.coach_card_details_hide else R.string.coach_card_details
                ),
                // As wide as the button, so that both start where the rows do.
                Modifier.widthIn(min = ButtonDefaults.MinWidth),
            )
        }
        Appearing(isOpen) { Column { rows.forEach { ChangeRow(it, color) } } }
    }
}

@Composable
private fun ChangeRow(row: CardRow, color: Color) {
    Row(
        Modifier.semantics(mergeDescendants = true) {}
            .fillMaxWidth()
            .padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        row.icon?.let { CircleIcon(it, IconSize.mark) }
        Column(Modifier.weight(1f)) {
            row.lines.forEachIndexed { index, line ->
                val typography = MaterialTheme.typography
                val isTitle = index == 0 && row.icon != null
                LineText(line, color, if (isTitle) typography.bodyLarge else typography.titleSmall)
            }
        }
    }
}

/** 1 h 10, was 50 min */
@Composable
private fun LineText(line: Line, color: Color, style: TextStyle) {
    val was =
        line.parts.map { part ->
            val before = part.before
            when {
                !part.isChanged || before == null -> null
                part.after == null -> stringResource(R.string.coach_card_no_longer, before)
                else -> stringResource(R.string.coach_card_was, before)
            }
        }
    val new = SpanStyle(color, fontWeight = FontWeight.ExtraBold)
    val text = buildAnnotatedString {
        line.label?.let { append("$it: ") }
        line.parts.forEachIndexed { i, part ->
            if (i > 0) append(DOT)
            val after = part.after
            if (after != null && part.isChanged) withStyle(new) { append(after) }
            else append(after.orEmpty())
            was[i]?.let { append(if (after == null) it else ", $it") }
        }
    }
    Text(text, color = Palette.muted, style = style)
}
