package de.hugin.app

import android.content.Context
import androidx.core.content.edit
import de.hugin.bridge.BridgeException
import de.hugin.bridge.ClaudeModel
import de.hugin.bridge.Hugin
import de.hugin.bridge.defaultClaudeModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val KEY = "claude.key"
private const val MODEL = "claude.model"
private const val NOTE_SEEN = "claude.note_seen"

data class ClaudeState(
    /** What asks Claude is only shown with one. */
    val hasKey: Boolean,
    val model: ClaudeModel,
    /** Whether the user knows what is sent. */
    val isNoteSeen: Boolean,
    /** Whether the phone could not decrypt the stored key. */
    val isKeyUnreadable: Boolean = false,
    val newKey: NewKey? = null,
)

/** Keeps the key of the Claude API on this phone and hands it to the core for each request. */
class Claude(private val context: Context, private val core: Core) {
    private val scope = MainScope()
    private val secrets = Secrets(context)
    private val settings by lazy {
        context.getSharedPreferences("settings", Context.MODE_PRIVATE)
    }

    private val _state = MutableStateFlow<ClaudeState?>(null)
    /** Null until it is read. */
    val state: StateFlow<ClaudeState?> = _state

    private var checking: Job? = null

    init {
        scope.launch { load() }
    }

    private suspend fun load() {
        var isUnreadable = false
        val hasKey =
            try {
                secrets.read(KEY) != null
            } catch (_: SecretUnreadable) {
                isUnreadable = true
                false
            }
        _state.value =
            withContext(Dispatchers.IO) {
                val model = settings.getString(MODEL, null)
                ClaudeState(
                    hasKey,
                    ClaudeModel.entries.find { it.name == model } ?: defaultClaudeModel(),
                    settings.getBoolean(NOTE_SEEN, false),
                    isUnreadable,
                )
            }
    }

    /** Asks Claude with the key and the chosen model. Throws [SecretUnreadable] if the key is. */
    suspend fun <T> ask(call: (hugin: Hugin, key: String, model: ClaudeModel) -> T): T {
        val model = state.filterNotNull().first().model
        val key =
            try {
                secrets.read(KEY).orEmpty()
            } catch (e: SecretUnreadable) {
                currentCoroutineContext().ensureActive()
                change { it.copy(isKeyUnreadable = true) }
                throw e
            }
        return try {
            core.writeOverNetwork { call(it, key, model) }
        } catch (e: BridgeException) {
            currentCoroutineContext().ensureActive()
            throw e
        }
    }

    /** Has Claude check a new key and stores it if it works. The one before stays if not. */
    fun save(key: String) {
        val state = _state.value ?: return
        if (state.newKey == NewKey.Checking) return
        change { it.copy(newKey = NewKey.Checking) }
        checking = scope.launch {
            try {
                core.read { it.checkClaudeKey(key, state.model) }
            } catch (e: BridgeException) {
                ensureActive()
                change { it.copy(newKey = NewKey.Refused(e)) }
                return@launch
            }
            ensureActive()
            withContext(NonCancellable) {
                val isStored = secrets.write(mapOf(KEY to key.trim()))
                change {
                    if (isStored)
                        it.copy(hasKey = true, isKeyUnreadable = false, newKey = NewKey.Saved)
                    else it.copy(newKey = NewKey.Refused(null))
                }
            }
        }
    }

    /** Forgets how the last check of a key ended, and gives up one that still runs. */
    fun clearNewKey() {
        checking?.cancel()
        change { it.copy(newKey = null) }
    }

    fun removeKey() {
        val check = checking
        clearNewKey()
        scope.launch {
            // It may be storing its key already.
            check?.join()
            val isRemoved = secrets.write(mapOf(KEY to null))
            if (isRemoved) change { it.copy(hasKey = false, isKeyUnreadable = false) }
        }
    }

    fun setModel(model: ClaudeModel) {
        change { it.copy(model = model) }
        settings.edit { putString(MODEL, model.name) }
    }

    fun noteSeen() {
        change { it.copy(isNoteSeen = true) }
        settings.edit { putBoolean(NOTE_SEEN, true) }
    }

    private fun change(new: (ClaudeState) -> ClaudeState) = _state.update { it?.let(new) }
}
