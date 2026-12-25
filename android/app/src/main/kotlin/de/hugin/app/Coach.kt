package de.hugin.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import de.hugin.bridge.BridgeException
import de.hugin.bridge.ClaudeModel
import de.hugin.bridge.Hugin
import java.time.LocalDateTime
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/**
 * Has Claude answer the questions to the coach. Outlives the chat, so that the answer is there when
 * it is opened again. The core keeps the questions and answers, this only which are under way.
 */
class Coach(val claude: Claude, private val core: Core) {
    private val scope = MainScope()

    /** By conversation. */
    private val asking = mutableStateMapOf<String, Job>()
    private val errors = mutableStateMapOf<String, Exception>()

    /** By card or proposal. */
    private val decisions = mutableMapOf<String, Decisions>()

    /** Whether a question is being stored. */
    var isStarting by mutableStateOf(false)
        private set

    /** Why the last question was not even stored. */
    var refused by mutableStateOf<BridgeException?>(null)
        private set

    /** The conversation of a question that was just sent, until the chat has [taken] it. */
    var started by mutableStateOf<String?>(null)
        private set

    fun isAsking(conversation: String): Boolean = conversation in asking

    /** Why the open question of the conversation has no answer, if that is known. */
    fun error(conversation: String): Exception? = errors[conversation]

    fun decisions(id: String): Decisions = decisions.getOrPut(id) { Decisions(core, scope) }

    /** The card or proposal is no longer shown. An error yet to come waits until it is again. */
    fun left(id: String) {
        if (decisions[id]?.isWriting == false) decisions -= id
    }

    /** Stores a question and asks it. Null begins a conversation. */
    fun send(conversation: String?, text: String, isReview: Boolean) {
        if (isStarting) return
        isStarting = true
        refused = null
        scope.launch {
            try {
                val id = core.write {
                    it.startCoachQuestion(conversation, text, isReview, LocalDateTime.now())
                }
                ask(id)
                started = id
            } catch (e: BridgeException) {
                refused = e
            }
            isStarting = false
        }
    }

    /** The chat shows it, or opens anew. */
    fun taken() {
        started = null
        refused = null
    }

    /** Asks the open question of a conversation, also once more. */
    fun ask(conversation: String) {
        if (conversation in asking) return
        errors -= conversation
        val job =
            scope.launch(start = CoroutineStart.LAZY) {
                val error =
                    try {
                        claude.ask { hugin, key, agreed ->
                            hugin.answerCoachQuestion(
                                key,
                                agreed,
                                conversation,
                                LocalDateTime.now(),
                            )
                        }
                        null
                    } catch (e: BridgeException) {
                        e
                    } catch (e: SecretUnreadable) {
                        e
                    }
                ensureActive()
                asking -= conversation
                if (error != null) errors[conversation] = error
            }
        asking[conversation] = job
        job.start()
    }

    /** Asks Sonnet from now on, this question first. */
    fun askSonnet(conversation: String) {
        scope.launch {
            try {
                core.write { it.setCoachModel(ClaudeModel.SONNET) }
                ask(conversation)
            } catch (e: BridgeException) {
                errors[conversation] = e
            }
        }
    }

    /** Gives up the answer; the question stays. What it costs is noted all the same. */
    fun cancel(conversation: String) {
        val job = asking[conversation]?.takeUnless { it.isCancelled } ?: return
        job.cancel()
        scope.launch {
            try {
                core.write { it.cancelCoachQuestion(conversation) }
            } catch (e: BridgeException) {
                core.fail(e)
            }
            asking -= conversation
        }
    }

    fun delete(conversation: String) {
        asking.remove(conversation)?.cancel()
        errors -= conversation
        core.send { it.deleteCoachConversation(conversation) }
    }
}

/** Writes one decision after the other in [scope], and keeps why the last one failed. */
class Decisions(private val core: Core, private val scope: CoroutineScope) {
    var isWriting by mutableStateOf(false)
        private set

    var error by mutableStateOf<BridgeException?>(null)
        private set

    fun decide(call: (Hugin) -> Unit) {
        if (isWriting) return
        isWriting = true
        error = null
        scope.launch {
            try {
                core.write(call)
            } catch (e: BridgeException) {
                error = e
            }
            isWriting = false
        }
    }
}
