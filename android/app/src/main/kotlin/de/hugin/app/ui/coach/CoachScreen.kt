package de.hugin.app.ui.coach

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import de.hugin.app.Coach
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.MovingScreens
import de.hugin.app.ui.components.askingBack
import de.hugin.bridge.BridgeException
import de.hugin.bridge.CoachReady
import java.io.Serializable
import java.time.LocalDate
import java.time.LocalDateTime
import kotlinx.coroutines.ensureActive

private enum class CoachPart {
    Chat,
    Conversations,
}

/** What is typed, and the ready question it began as. */
data class Draft(val text: String = "", val ready: CoachReady? = null) : Serializable {
    /** Whether the user wrote or changed it, so that nothing may replace it unasked. */
    @Composable
    fun isOwn(): Boolean = text.isNotBlank() && text != ready?.let { stringResource(it.text) }
}

/**
 * The chat with the coach, and over it the list of conversations. With a [question] it opens with
 * that in the field, in a new conversation unless it reviews a week that was asked about. The next
 * question is about the [week], if there is one.
 */
@Composable
fun CoachScreen(
    core: Core,
    coach: Coach,
    today: LocalDate,
    question: CoachReady?,
    week: LocalDate?,
    onPage: (String) -> Unit,
    onBack: () -> Unit,
    onOpenClaude: () -> Unit,
    onOpenAbout: () -> Unit,
) {
    var part by rememberSaveable { mutableStateOf(CoachPart.Chat) }
    // Null is a new one.
    var conversation by rememberSaveable { mutableStateOf<String?>(null) }
    var isChosen by rememberSaveable { mutableStateOf(false) }
    var draft by rememberSaveable { mutableStateOf(Draft()) }
    var askedWeek by rememberSaveable { mutableStateOf(week) }
    val asked = question?.let { Draft(stringResource(it.text), it) }
    LaunchedEffect(Unit) {
        if (isChosen) return@LaunchedEffect
        coach.taken()
        val open =
            try {
                val isReview = question == CoachReady.REVIEW_WEEK
                if (question != null && !isReview) null
                else core.read { it.coachConversationToOpen(isReview, LocalDateTime.now()) }
            } catch (e: BridgeException) {
                ensureActive()
                core.fail(e)
                return@LaunchedEffect
            }
        ensureActive()
        conversation = open
        if (open == null && asked != null) draft = asked
        isChosen = true
    }
    LaunchedEffect(coach.started) {
        conversation = coach.started ?: return@LaunchedEffect
        draft = Draft()
        askedWeek = null
        coach.taken()
    }

    val back = askingBack(draft.isOwn(), onBack, stringResource(R.string.coach_discard_question))
    LaunchedEffect(part) { onPage("Coach: ${part.name}") }
    val backToChat = { part = CoachPart.Chat }
    val states = rememberSaveableStateHolder()
    MovingScreens(
        part,
        previous = CoachPart.Chat.takeIf { part != it },
        backToChat,
        id = { it },
        direction = { _, to -> if (to == CoachPart.Chat) -1 else 1 },
    ) { shown ->
        when (shown) {
            CoachPart.Chat ->
                states.SaveableStateProvider(shown) {
                    Chat(
                        core,
                        coach,
                        today,
                        conversation,
                        isChosen,
                        askedWeek,
                        onForgetWeek = { askedWeek = null },
                        draft,
                        onDraft = { draft = it },
                        ChatActions(
                            onBack = back,
                            onNew = { conversation = null },
                            onOpenConversations = { part = CoachPart.Conversations },
                            onOpenAbout = onOpenAbout,
                            onOpenClaude = onOpenClaude,
                        ),
                    )
                }
            CoachPart.Conversations ->
                Conversations(
                    core,
                    coach,
                    today,
                    onBack = backToChat,
                    onOpen = {
                        conversation = it
                        backToChat()
                    },
                )
        }
    }
}
