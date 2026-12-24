package de.hugin.app.ui.coach

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Button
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import de.hugin.app.Coach
import de.hugin.app.Decisions
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.food.Line as Message
import de.hugin.app.ui.plan.RowIcon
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

/** How many changes a card shows before it is opened. */
private const val MOST_ROWS = 6

/** Those on the card or proposal with this [id]. */
@Composable
fun rememberDecisions(coach: Coach, id: String): Decisions {
    val decisions = remember(coach, id) { coach.decisions(id) }
    DisposableEffect(coach, id) { onDispose { coach.left(id) } }
    return decisions
}

/** Decline and Accept, below each other when a large font needs it. */
@Composable
fun DeclineOrAccept(decisions: Decisions, decline: (Hugin) -> Unit, accept: (Hugin) -> Unit) {
    Box(
        Modifier.fillMaxWidth().padding(top = Space.tight),
        contentAlignment = Alignment.CenterEnd,
    ) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.gap, Alignment.End)) {
            val modifier = Modifier.heightIn(min = Space.touchTarget)
            val isEnabled = !decisions.isWriting
            OutlinedButton({ decisions.decide(decline) }, modifier, isEnabled) {
                Text(stringResource(R.string.coach_decline))
            }
            Button({ decisions.decide(accept) }, modifier, isEnabled) {
                Text(stringResource(R.string.coach_accept))
            }
        }
    }
}

/** Changes the coach proposes, or what became of them. */
@Composable
fun ChangeCard(coach: Coach, card: CoachCard, today: LocalDate) {
    val decisions = rememberDecisions(coach, card.id)
    val state = card.state
    val counts = state is CoachCardState.Open || state is CoachCardState.Accepted
    // A second tap must not accept what the card shows only since the first.
    HuginCard(Modifier.ignoringTapsAfter(state to card.seen, SETTLE_MILLIS)) {
        CardLabel(
            R.drawable.ic_coach,
            stringResource(
                if (card.change is CoachChange.Goal) R.string.coach_card_goal
                else R.string.coach_card_plan
            ),
        )
        About(card.reason)
        if (card.change is CoachChange.Unreadable) {
            Message(stringResource(R.string.coach_card_unreadable))
        } else {
            Rows(card.change.rows(today), counts)
        }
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
    }
}

@Composable
private fun Accepted() = State(R.drawable.ic_done, R.string.coach_card_accepted, Palette.accent)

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

/**
 * The first of [rows], and the others once the card is opened. What is new stands out if it
 * [counts].
 */
@Composable
private fun Rows(rows: List<CardRow>, counts: Boolean) {
    var isOpen by rememberSaveable { mutableStateOf(false) }
    // A button in place of a single row would save nothing.
    val shown = if (isOpen || rows.size <= MOST_ROWS + 1) rows else rows.take(MOST_ROWS)
    val color = if (counts) Palette.text else Palette.muted
    shown.forEachIndexed { i, row ->
        if (row.icon != null) {
            Row(
                Modifier.spoken(row).fillMaxWidth().padding(vertical = Space.tight),
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                RowIcon(row.icon)
                Column(Modifier.weight(1f)) {
                    row.lines.forEachIndexed { line, it ->
                        val typography = MaterialTheme.typography
                        val style = if (line == 0) typography.bodyLarge else typography.titleSmall
                        LineText(it, row.isRemoved, color, style)
                    }
                }
            }
        } else {
            if (shown.getOrNull(i - 1)?.icon != null) {
                Label(stringResource(R.string.coach_card_follows))
            }
            Column(Modifier.spoken(row).fillMaxWidth()) {
                row.lines.forEach {
                    LineText(it, row.isRemoved, color, MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
    val hidden = rows.size - shown.size
    if (hidden > 0) {
        TextButton({ isOpen = true }, Modifier.heightIn(min = Space.touchTarget)) {
            Text(pluralStringResource(R.plurals.coach_card_more, hidden, hidden))
        }
    }
}

private const val BETWEEN = " \u00B7 "

/** The old struck through before the new. */
@Composable
private fun LineText(line: Line, isRemoved: Boolean, color: Color, style: TextStyle) {
    val old = SpanStyle(textDecoration = TextDecoration.LineThrough)
    val new = SpanStyle(color, fontWeight = FontWeight.ExtraBold)
    val text = buildAnnotatedString {
        line.label?.let { append("$it: ") }
        line.parts.forEachIndexed { i, part ->
            if (i > 0) append(BETWEEN)
            if (isRemoved || part.isChanged) {
                part.before?.let { withStyle(old) { append(it) } }
                if (isRemoved) return@forEachIndexed
                if (part.before != null && part.after != null) append(" ")
                part.after?.let { withStyle(new) { append(it) } }
            } else {
                append(part.after.orEmpty())
            }
        }
    }
    Text(text, color = Palette.muted, style = style)
}

/** What is struck through or stands out, in words. */
@Composable
private fun Modifier.spoken(row: CardRow): Modifier {
    val lines =
        row.lines.map { line ->
            val parts =
                line.parts.map { part ->
                    val before = part.before
                    val after = part.after
                    when {
                        row.isRemoved || before == after -> before.orEmpty()
                        before == null -> stringResource(R.string.coach_card_now, after.orEmpty())
                        after == null -> stringResource(R.string.coach_card_no_longer, before)
                        else -> stringResource(R.string.coach_card_instead, after, before)
                    }
                }
            listOfNotNull(line.label, parts.joinToString()).joinToString(": ")
        }
    val text = lines.joinToString(". ")
    return clearAndSetSemantics { contentDescription = text }
}
