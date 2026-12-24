package de.hugin.app.ui.coach

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.ClaudeKey
import de.hugin.app.ClaudeState
import de.hugin.app.Coach
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.ClaudeNote
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.PillButton
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.plan.weekRange
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.CoachConversation
import de.hugin.bridge.CoachExchangeState
import de.hugin.bridge.CoachReady
import java.time.LocalDate
import java.time.LocalDateTime
import kotlinx.coroutines.flow.first

private const val MOST_LINES = 4

/** What the chat leads to. */
class ChatActions(
    val onBack: () -> Unit,
    val onNew: () -> Unit,
    val onOpenConversations: () -> Unit,
    val onOpenAbout: () -> Unit,
    val onOpenClaude: () -> Unit,
)

/** What was read for the conversation [id]. */
private class Shown(
    val id: String?,
    val conversation: CoachConversation?,
    val ready: List<CoachReady>,
    /** Whether the answer was still on its way before this was read. */
    val isAsking: Boolean,
)

/** What sends the open question to Claude, or a new one. */
enum class Ask {
    Question,
    Again,
    Sonnet,
}

/**
 * The conversation [id], or a new one with ready questions, over the field for the next one, which
 * is about the [week] if there is one.
 */
@Composable
fun Chat(
    core: Core,
    coach: Coach,
    today: LocalDate,
    id: String?,
    isChosen: Boolean,
    week: LocalDate?,
    onForgetWeek: () -> Unit,
    draft: Draft,
    onDraft: (Draft) -> Unit,
    actions: ChatActions,
) {
    val access = coach.claude.state.collectAsStateWithLifecycle().value
    val isUnderWay = id != null && coach.isAsking(id)
    val read =
        core
            .query(id, today, isUnderWay) {
                if (id == null) Shown(null, null, it.coachReady(LocalDateTime.now()), false)
                else
                    Shown(
                        id,
                        it.coachConversation(id, LocalDateTime.now()),
                        emptyList(),
                        isUnderWay,
                    )
            }
            ?.value
    val focus = LocalFocusManager.current
    // Waits until the user knows what is sent.
    var pending by rememberSaveable { mutableStateOf<Ask?>(null) }
    var isNoteOpen by rememberSaveable { mutableStateOf(false) }
    val otherWeek = week?.takeIf { it != mondayOf(weekPage(today)) }?.let { weekRange(it, today) }
    // Claude knows the week of today by itself.
    val question =
        if (otherWeek == null) draft.text
        else stringResource(R.string.coach_question_of_week, otherWeek, draft.text)
    fun send(ask: Ask) {
        focus.clearFocus()
        when (ask) {
            Ask.Question -> {
                // Another week does not settle the one that is due.
                val isReview = draft.ready == CoachReady.REVIEW_WEEK && otherWeek == null
                coach.send(id, question, isReview)
            }
            Ask.Again -> id?.let(coach::ask)
            Ask.Sonnet -> id?.let(coach::askSonnet)
        }
    }
    val ask = { ask: Ask -> if (access?.isCoachNoteSeen == true) send(ask) else pending = ask }
    val isGone = read != null && read.id == id && id != null && read.conversation == null
    LaunchedEffect(isGone) { if (isGone) actions.onNew() }

    // Not the insets of the keyboard, for the field stays above it.
    Scaffold(Modifier.imePadding()) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Box(Modifier.padding(Space.screen)) {
                SubHeader(stringResource(R.string.coach), actions.onBack) {
                    if (week != null) {
                        PillButton(
                            otherWeek ?: stringResource(R.string.plan_this_week),
                            icon = R.drawable.ic_close,
                            onClick = onForgetWeek,
                        )
                    } else if (id != null) {
                        RoundButton(
                            R.drawable.ic_plus,
                            stringResource(R.string.coach_new),
                            actions.onNew,
                        )
                    }
                    Menu(actions, onOpenNote = { isNoteOpen = true })
                }
            }
            val shown = read?.takeIf { isChosen && it.id == id && !isGone } ?: return@Column
            // Until what became of the question was read too.
            val isAsking = isUnderWay || shown.isAsking
            val list = rememberSaveable(id, saver = LazyListState.Saver) { LazyListState() }
            KeepBottom(list)
            LazyColumn(
                Modifier.weight(1f).fillMaxWidth(),
                list,
                contentPadding =
                    PaddingValues(start = Space.screen, end = Space.screen, bottom = Space.gap),
                verticalArrangement =
                    if (shown.conversation == null)
                        Arrangement.spacedBy(Space.gap, Alignment.Bottom)
                    else Arrangement.spacedBy(Space.gap),
            ) {
                if (shown.conversation == null) {
                    item("about") {
                        Box(Modifier.padding(horizontal = Space.tight)) {
                            About(stringResource(R.string.coach_about))
                        }
                    }
                    // One that was tapped is in the field, and none may replace what was typed.
                    if (draft.text.isBlank()) {
                        items(shown.ready, key = { it.name }) { ready ->
                            val text = stringResource(ready.text)
                            HuginCard(
                                onClick = {
                                    onDraft(Draft(text, ready))
                                    if (access != null && access.key != ClaudeKey.STORED)
                                        actions.onOpenClaude()
                                },
                                contentPadding =
                                    PaddingValues(horizontal = Space.card, vertical = Space.gap),
                            ) {
                                Text(text, style = MaterialTheme.typography.bodyLarge)
                            }
                        }
                    }
                } else {
                    exchanges(
                        coach,
                        shown.conversation,
                        isAsking,
                        today,
                        ask.takeIf { access?.key == ClaudeKey.STORED },
                        actions.onNew,
                    )
                }
            }
            shown.conversation?.let { ShowLatest(it, isAsking, list) }
            val isNew = shown.conversation?.isNew == true
            LaunchedEffect(id, isNew) {
                if (id != null && isNew) core.send { it.seeCoachConversation(id) }
            }
            access?.let {
                Composer(
                    it,
                    coach.refused,
                    isWaiting = isAsking || coach.isStarting,
                    draft,
                    when {
                        week == null -> stringResource(R.string.coach_question)
                        otherWeek == null -> stringResource(R.string.coach_question_this_week)
                        else -> stringResource(R.string.coach_question_about, otherWeek)
                    },
                    onDraft,
                    onSend = { ask(Ask.Question) },
                    actions.onOpenClaude,
                )
            }
        }
    }
    pending?.let {
        ClaudeNote(
            onContinue = {
                pending = null
                coach.claude.coachNoteSeen()
                send(it)
            },
            onClose = { pending = null },
            text = R.string.coach_note,
        )
    }
    if (isNoteOpen) {
        ClaudeNote(null, onClose = { isNoteOpen = false }, R.string.coach_note)
    }
}

/** Keeps the end of what is shown where it is when the keyboard or a longer question takes room. */
@Composable
private fun KeepBottom(list: LazyListState) {
    LaunchedEffect(list) {
        var height = 0
        snapshotFlow { list.layoutInfo.viewportSize.height }
            .collect {
                val lost = height - it
                // At its end the list keeps it by itself when it gets more room.
                if (height > 0 && (lost > 0 || list.canScrollForward)) {
                    list.dispatchRawDelta(lost.toFloat())
                }
                height = it
            }
    }
}

/**
 * Scrolls to what is new: an answer to its beginning, under the end of its question. Once for each,
 * so that coming back stays where it was read.
 */
@Composable
private fun ShowLatest(conversation: CoachConversation, isAsking: Boolean, list: LazyListState) {
    val last = conversation.exchanges.lastOrNull() ?: return
    val state =
        when {
            last.state is CoachExchangeState.Answered -> "answered"
            isAsking -> "asking"
            else -> "open"
        }
    val latest = "${last.id} $state"
    var scrolledTo by rememberSaveable(conversation.id) { mutableStateOf<String?>(null) }
    val rows = conversation.rows
    LaunchedEffect(latest, rows) {
        if (scrolledTo == latest) return@LaunchedEffect
        val laidOut =
            snapshotFlow { list.layoutInfo }
                .first { it.totalItemsCount == rows && it.viewportSize.height > 0 }
        val answer = conversation.lastAnswerRow
        val offset = -laidOut.viewportSize.height / 4
        if (scrolledTo == null) list.scrollToItem(answer, offset)
        else list.animateScrollToItem(answer, offset)
        scrolledTo = latest
    }
}

@Composable
private fun Menu(actions: ChatActions, onOpenNote: () -> Unit) {
    var isOpen by remember { mutableStateOf(false) }
    Box {
        RoundButton(R.drawable.ic_more, stringResource(R.string.coach_more), { isOpen = true })
        DropdownMenu(isOpen, { isOpen = false }) {
            MenuItem(R.drawable.ic_coach, stringResource(R.string.coach_conversations)) {
                isOpen = false
                actions.onOpenConversations()
            }
            MenuItem(R.drawable.ic_pencil, stringResource(R.string.coach_page)) {
                isOpen = false
                actions.onOpenAbout()
            }
            MenuItem(R.drawable.ic_lock, stringResource(R.string.claude_note_title)) {
                isOpen = false
                onOpenNote()
            }
        }
    }
}

@Composable
private fun MenuItem(@DrawableRes icon: Int, text: String, onClick: () -> Unit) {
    DropdownMenuItem(
        text = { Text(text, style = MaterialTheme.typography.bodyLarge) },
        onClick = onClick,
        leadingIcon = {
            Icon(
                painterResource(icon),
                contentDescription = null,
                Modifier.size(IconSize.large),
                tint = Palette.muted,
            )
        },
    )
}

/** The field and Send, or without a key the way to one. */
@Composable
private fun Composer(
    access: ClaudeState,
    refused: BridgeException?,
    isWaiting: Boolean,
    draft: Draft,
    placeholder: String,
    onDraft: (Draft) -> Unit,
    onSend: () -> Unit,
    onOpenClaude: () -> Unit,
) {
    val modifier =
        Modifier.fillMaxWidth()
            .padding(start = Space.screen, end = Space.screen, bottom = Space.screen)
    val missing =
        when (access.key) {
            ClaudeKey.NONE -> R.string.coach_no_key
            ClaudeKey.UNREADABLE -> R.string.claude_key_unreadable
            ClaudeKey.STORED -> null
        }
    if (missing != null) {
        HuginCard(modifier) {
            Text(
                stringResource(missing),
                style = MaterialTheme.typography.bodyMedium,
            )
            Button(
                onOpenClaude,
                Modifier.padding(top = Space.tight)
                    .fillMaxWidth()
                    .heightIn(min = Space.touchTarget),
            ) {
                Text(stringResource(R.string.coach_open_settings))
            }
        }
        return
    }
    val canSend = draft.text.isNotBlank() && !isWaiting
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Space.tight)) {
        refused?.let { ErrorText(it.text()) }
        Surface(
            shape = MaterialTheme.shapes.medium,
            color = Palette.surface,
            shadowElevation = Space.lift,
        ) {
            Row(verticalAlignment = Alignment.Bottom) {
                Field(draft, placeholder, onDraft, Modifier.weight(1f))
                RoundButton(
                    R.drawable.ic_send,
                    stringResource(R.string.coach_send),
                    onSend,
                    Modifier.padding((Space.addButton - Space.touchTarget) / 2),
                    color = if (canSend) Palette.accent else Palette.track,
                    contentColor = if (canSend) Palette.onAccent else Palette.text,
                    enabled = canSend,
                )
            }
        }
    }
}

@Composable
private fun Field(
    draft: Draft,
    placeholder: String,
    onDraft: (Draft) -> Unit,
    modifier: Modifier,
) {
    TextField(
        draft.text,
        // It stays the ready question while it is only changed.
        { text -> onDraft(Draft(text, draft.ready.takeIf { text.isNotBlank() })) },
        modifier,
        textStyle = MaterialTheme.typography.bodyLarge,
        placeholder = { Text(placeholder, style = MaterialTheme.typography.bodyLarge) },
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
        maxLines = MOST_LINES,
        colors =
            TextFieldDefaults.colors(
                focusedContainerColor = Palette.surface,
                unfocusedContainerColor = Palette.surface,
                focusedIndicatorColor = Color.Transparent,
                unfocusedIndicatorColor = Color.Transparent,
            ),
    )
}
