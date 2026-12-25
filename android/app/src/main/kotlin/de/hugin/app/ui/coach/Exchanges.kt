package de.hugin.app.ui.coach

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDecoration
import de.hugin.app.Coach
import de.hugin.app.R
import de.hugin.app.ui.claudeErrorText
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.costText
import de.hugin.app.ui.food.Line
import de.hugin.app.ui.food.Waiting
import de.hugin.app.ui.plan.range
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.BridgeException
import de.hugin.bridge.CoachAboutProposal
import de.hugin.bridge.CoachCard
import de.hugin.bridge.CoachConversation
import de.hugin.bridge.CoachDecision
import de.hugin.bridge.CoachExchange
import de.hugin.bridge.CoachExchangeState
import de.hugin.bridge.dayAt
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

private val CoachExchange.proposals: List<CoachAboutProposal>
    get() = (state as? CoachExchangeState.Answered)?.proposals.orEmpty()

private val CoachExchange.cards: List<CoachCard>
    get() = (state as? CoachExchangeState.Answered)?.cards.orEmpty()

/** Its question, its answer and what the answer proposes. */
private val CoachExchange.rows: Int
    get() = 2 + cards.size + proposals.size

/** Not while the last question is open, for it would stay behind. */
private val CoachConversation.offersNew: Boolean
    get() = isLong && exchanges.lastOrNull()?.state is CoachExchangeState.Answered

/** How many rows [exchanges] has: those of its exchanges, the cost and more. */
val CoachConversation.rows: Int
    get() = exchanges.sumOf { it.rows } + listOf(cost > 0, offersNew).count { it }

val CoachConversation.lastAnswerRow: Int
    get() = exchanges.dropLast(1).sumOf { it.rows } + 1

private fun CoachExchange.day(): LocalDate =
    dayAt(Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDateTime())

private const val ITEM = "- "
private const val BULLET = "\u2022"

/** Without [onAsk] nothing can be asked. */
fun LazyListScope.exchanges(
    coach: Coach,
    conversation: CoachConversation,
    isAsking: Boolean,
    today: LocalDate,
    onAsk: ((Ask) -> Unit)?,
    onNew: () -> Unit,
) {
    val days = conversation.exchanges.map { it.day() }
    conversation.exchanges.forEachIndexed { i, exchange ->
        item("question ${exchange.id}", "question") {
            // An old answer is about the days around it.
            Question(exchange.question, days[i].takeIf { it != days.getOrElse(i - 1) { today } })
        }
        item("answer ${exchange.id}", "answer") {
            val isLatest = i == conversation.exchanges.lastIndex
            Box(Modifier.semantics { if (isLatest) liveRegion = LiveRegionMode.Polite }) {
                when (val state = exchange.state) {
                    is CoachExchangeState.Answered -> Answer(state, today)
                    is CoachExchangeState.Open ->
                        Open(coach, conversation.id, isAsking, state.isAsked, onAsk)
                }
            }
        }
        exchange.cards.forEach { item("card ${it.id}", "card") { ChangeCard(coach, it, today) } }
        exchange.proposals.forEach {
            item("proposal ${it.id}", "proposal") { Proposal(coach, it) }
        }
    }
    if (conversation.cost > 0) {
        item("cost") {
            Caption(
                stringResource(R.string.coach_cost, costText(conversation.cost)),
                Modifier.padding(horizontal = Space.tight),
            )
        }
    }
    if (conversation.offersNew) {
        item("long") {
            HuginCard {
                Line(stringResource(R.string.coach_long))
                OutlinedButton(
                    onNew,
                    Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                ) {
                    Text(stringResource(R.string.coach_new))
                }
            }
        }
    }
}

@Composable
private fun Question(text: String, day: LocalDate?) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.End) {
        day?.let { Caption(it.withWeekday(), Modifier.padding(Space.tight)) }
        Surface(
            Modifier.padding(start = Space.touchTarget),
            MaterialTheme.shapes.small.copy(bottomEnd = CornerSize(Radius.barEnd)),
            Palette.accent,
            Palette.onAccent,
        ) {
            SelectionContainer {
                Text(
                    text,
                    Modifier.padding(horizontal = Space.card, vertical = Space.gap),
                    style = MaterialTheme.typography.bodyLarge,
                )
            }
        }
    }
}

@Composable
private fun Answer(answer: CoachExchangeState.Answered, today: LocalDate) {
    Column(
        Modifier.padding(horizontal = Space.tight),
        Arrangement.spacedBy(Space.tight),
    ) {
        SelectionContainer {
            Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
                answer.text.lines().filter { it.isNotBlank() }.forEach { AnswerLine(it) }
            }
        }
        answer.lookedUp.forEach {
            Caption(stringResource(R.string.coach_looked_up, range(it.from, it.to, today)))
        }
    }
}

/** One that starts with a dash is an item of a list. */
@Composable
private fun AnswerLine(line: String) {
    val style = MaterialTheme.typography.bodyLarge
    val item = line.trimStart().takeIf { it.startsWith(ITEM) }?.removePrefix(ITEM)
    if (item == null) {
        Text(line, style = style)
    } else {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.tight)) {
            Text(BULLET, style = style)
            Text(item, style = style)
        }
    }
}

/** Waits for the answer, or says why there is none and offers to ask again. */
@Composable
private fun Open(
    coach: Coach,
    conversation: String,
    isAsking: Boolean,
    isAsked: Boolean,
    onAsk: ((Ask) -> Unit)?,
) {
    val error = coach.error(conversation)
    // The buttons take each other's place.
    HuginCard(Modifier.ignoringTapsAfter(isAsking, SETTLE_MILLIS)) {
        if (isAsking) {
            Waiting({ coach.cancel(conversation) }, R.string.coach_thinking)
            return@HuginCard
        }
        when {
            // The button below is the way out that the text would name.
            error is BridgeException.ClaudeRetentionNeeded ->
                Line(stringResource(R.string.coach_retention_needed), isError = true)
            error != null -> Line(claudeErrorText(error), isError = true)
            isAsked -> Line(stringResource(R.string.coach_interrupted), isError = true)
            else -> Line(stringResource(R.string.coach_unanswered))
        }
        if (onAsk == null) return@HuginCard
        val modifier = Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)
        if (error is BridgeException.ClaudeRetentionNeeded) {
            OutlinedButton({ onAsk(Ask.Again) }, modifier) {
                Text(stringResource(R.string.coach_ask_again))
            }
            Button({ onAsk(Ask.Sonnet) }, modifier) {
                Text(stringResource(R.string.coach_ask_sonnet))
            }
        } else {
            Button({ onAsk(Ask.Again) }, modifier) {
                Text(stringResource(R.string.coach_ask_again))
            }
        }
    }
}

/** A line for the page about the user, until it is accepted or declined. */
@Composable
private fun Proposal(coach: Coach, proposal: CoachAboutProposal) {
    val decisions = rememberDecisions(coach, proposal.id)
    HuginCard(Modifier.ignoringTapsAfter(proposal.decision, SETTLE_MILLIS)) {
        Label(stringResource(R.string.coach_proposal))
        SelectionContainer {
            Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
                proposal.replaces?.let {
                    val spoken = stringResource(R.string.coach_proposal_old, it)
                    Text(
                        it,
                        Modifier.semantics { contentDescription = spoken },
                        color = Palette.muted,
                        textDecoration = TextDecoration.LineThrough,
                        style = MaterialTheme.typography.titleSmall,
                    )
                }
                Text(proposal.line, style = MaterialTheme.typography.bodyLarge)
            }
        }
        decisions.error?.let { ErrorText(it.text()) }
        when (proposal.decision) {
            CoachDecision.OPEN ->
                DeclineOrAccept(
                    decisions,
                    decline = { it.declineCoachAbout(proposal.id) },
                    accept = { it.acceptCoachAbout(proposal.id) },
                )
            CoachDecision.ACCEPTED -> Line(stringResource(R.string.coach_accepted))
            CoachDecision.DECLINED -> Line(stringResource(R.string.coach_declined))
            CoachDecision.OUTDATED -> Line(stringResource(R.string.coach_proposal_outdated))
        }
    }
}
