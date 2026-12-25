package de.hugin.app

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Hugin
import de.hugin.bridge.dayAt
import java.time.LocalDate
import java.time.LocalDateTime
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.onSubscription
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** The day it is, which begins at 4:00. The calendar is only for Garmin. */
fun currentDay(): LocalDate = dayAt(LocalDateTime.now())

/**
 * The one way from Kotlin into the Rust core. Calls run off the main thread; a [write] announces on
 * [changes] that data changed, and screens query again. Its writes are noted in the [Steps] as
 * being about one [Subject]: [about] gives the others.
 */
class Core private constructor(private val shared: Shared, private val subject: Subject) {
    constructor(steps: Steps, open: () -> Hugin) : this(Shared(steps, open), Subject.Other)

    private class Shared(val steps: Steps, open: () -> Hugin) {
        val hugin by lazy(open)
        val scope = MainScope()
        val writing = Mutex()
        val changes =
            MutableSharedFlow<Unit>(
                extraBufferCapacity = 1,
                onBufferOverflow = BufferOverflow.DROP_OLDEST,
            )
        val failure = MutableStateFlow<BridgeException?>(null)
        val refusal = MutableStateFlow<BridgeException?>(null)
        val cores by lazy { Subject.entries.associateWith { Core(this, it) } }
    }

    /** The same core for writes about a [subject], always the same object. */
    fun about(subject: Subject): Core = shared.cores.getValue(subject)

    val changes: SharedFlow<Unit> = shared.changes

    /** What could not be read or written, which the app shows in place of the screens. */
    val failure: StateFlow<BridgeException?> = shared.failure

    fun fail(e: BridgeException) {
        shared.failure.value = e
    }

    /** Why the last write was refused, which the app says over the screens. */
    val refusal: StateFlow<BridgeException?> = shared.refusal

    /**
     * For a write without a form that says why it failed. Damaged data is always a [failure], and
     * [refuse] says anything else.
     */
    fun report(
        e: BridgeException,
        refuse: (BridgeException) -> Unit = { shared.refusal.value = it },
    ) {
        when (e) {
            is BridgeException.Store,
            is BridgeException.DataDamaged -> fail(e)
            else -> refuse(e)
        }
    }

    fun refusalShown() {
        shared.refusal.value = null
    }

    /** Clears a [failure] and lets every query read again. */
    fun retry() {
        if (shared.failure.value == null) return
        shared.failure.value = null
        shared.changes.tryEmit(Unit)
    }

    suspend fun <T> read(call: (Hugin) -> T): T = withContext(Dispatchers.IO) { call(shared.hugin) }

    /**
     * Writes one after the other, in the order of the calls. Announces the change inside the call,
     * so that a caller that left meanwhile cannot lose it.
     */
    suspend fun <T> write(call: (Hugin) -> T): T =
        shared.writing.withLock { announce(call, shared.steps::wrote) }

    /**
     * A [write] that waits for the network. The others go on meanwhile, so it is only for calls
     * that leave the database free while they wait. Also announces one that failed, for that is
     * noted.
     */
    suspend fun <T> writeOverNetwork(call: (Hugin) -> T): T =
        announce(call, shared.steps::wroteOverNetwork)

    private suspend fun <T> announce(
        call: (Hugin) -> T,
        note: (Subject, isRefused: Boolean) -> Unit,
    ): T =
        withContext(Dispatchers.IO) {
            var isRefused = true
            try {
                call(shared.hugin).also { isRefused = false }
            } finally {
                note(subject, isRefused)
                shared.changes.tryEmit(Unit)
            }
        }

    /**
     * A [write] nobody waits for: it also happens when the screen that sent it is left at once. One
     * that fails goes to [report].
     */
    fun send(call: (Hugin) -> Unit) {
        shared.scope.launch {
            try {
                write(call)
            } catch (e: BridgeException) {
                report(e)
            }
        }
    }
}

class Loaded<T>(val value: T)

/**
 * What [call] returns, read again after every write and when [keys] change; null until the first
 * read is back. While the app is not visible nothing is read, and once when it is again. When
 * [keys] change, the old result stays until the new read returns. [keys] are the values [call]
 * uses. A read that fails goes to [Core.failure].
 */
@Composable
fun <T> Core.query(vararg keys: Any?, call: (Hugin) -> T): Loaded<T>? {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val result by
        produceState<Loaded<T>?>(null, this, lifecycle, *keys) {
            lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
                changes
                    .onSubscription { emit(Unit) }
                    .collect {
                        try {
                            value = Loaded(read(call))
                        } catch (e: BridgeException) {
                            fail(e)
                        }
                    }
            }
        }
    return result
}
