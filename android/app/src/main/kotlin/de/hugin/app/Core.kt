package de.hugin.app

import de.hugin.bridge.Hugin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.withContext

/**
 * The one way from Kotlin into the Rust core. Calls run off the main thread; a [write] announces on
 * [changes] that data changed, and screens query again.
 */
class Core(open: () -> Hugin) {
    private val hugin by lazy(open)
    private val _changes = MutableSharedFlow<Unit>(extraBufferCapacity = 1)
    val changes: SharedFlow<Unit> = _changes

    suspend fun <T> read(call: (Hugin) -> T): T = withContext(Dispatchers.IO) { call(hugin) }

    suspend fun <T> write(call: (Hugin) -> T): T =
        withContext(Dispatchers.IO) { call(hugin) }.also { _changes.tryEmit(Unit) }
}
