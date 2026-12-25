package de.hugin.app.ui.components

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetState
import androidx.compose.material3.SheetValue
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import de.hugin.app.Core
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.Hugin
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * A sheet over the current screen, as high as its content, or first half as high as the screen. The
 * [footer] stays below what scrolls.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HuginSheet(
    onClose: () -> Unit,
    state: SheetState = rememberHuginSheetState(),
    scroll: ScrollState = rememberScrollState(),
    footer: @Composable () -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    // Inside the sheet this inset would change its height near the top of the screen. After a drag
    // it would then count as still moving, and take no taps.
    ModalBottomSheet(onClose, Modifier.statusBarsPadding(), sheetState = state) {
        Column(
            Modifier.weight(1f, fill = false)
                .fillMaxWidth()
                .verticalScroll(scroll)
                .padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
            content = content,
        )
        footer()
    }
}

/** The room around the buttons that are the footer of a sheet. */
fun Modifier.asFooter(): Modifier =
    padding(start = Space.screen, end = Space.screen, top = Space.gap, bottom = Space.screen)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun rememberHuginSheetState(opensHalf: Boolean = false): SheetState =
    rememberBottomSheetState(
        initialValue = SheetValue.Hidden,
        enabledValues =
            if (opensHalf) SheetValue.entries.toSet()
            else setOf(SheetValue.Hidden, SheetValue.Expanded),
    )

/** Writes what a sheet holds and closes it, or keeps it open with the [error]. */
@OptIn(ExperimentalMaterial3Api::class)
class SheetWriter(
    private val core: Core,
    val state: SheetState,
    private val scope: CoroutineScope,
    private val onClose: () -> Unit,
) {
    var error by mutableStateOf<BridgeException?>(null)
    var isWriting by mutableStateOf(false)
        private set

    /** Whether it is written and the sheet closes. */
    var isDone by mutableStateOf(false)
        private set

    fun <T> writeAndClose(onWritten: (T) -> Unit = {}, call: (Hugin) -> T) =
        write(call) {
            onWritten(it)
            true
        }

    /** Like [writeAndClose], but the sheet stays open unless [closes] accepts the result. */
    fun <T> write(call: (Hugin) -> T, closes: (T) -> Boolean) {
        if (isWriting) return
        isWriting = true
        scope.launch {
            val result =
                try {
                    core.write(call)
                } catch (e: BridgeException) {
                    error = e
                    isWriting = false
                    return@launch
                }
            if (!closes(result)) {
                isWriting = false
                return@launch
            }
            isDone = true
            // A drag can interrupt the animation; the sheet closes all the same.
            try {
                state.hide()
            } finally {
                onClose()
            }
        }
    }
}

/** Closes a sheet that hands over its result without a write. */
@OptIn(ExperimentalMaterial3Api::class)
class SheetCloser(
    val state: SheetState,
    private val scope: CoroutineScope,
    private val onClose: () -> Unit,
) {
    private var isClosing = false

    /** Calls [handOver] once, also after a double tap. */
    fun close(handOver: () -> Unit) {
        if (isClosing) return
        isClosing = true
        handOver()
        scope.launch {
            try {
                state.hide()
            } finally {
                onClose()
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun rememberSheetCloser(onClose: () -> Unit): SheetCloser {
    val state = rememberHuginSheetState()
    val scope = rememberCoroutineScope()
    val close by rememberUpdatedState(onClose)
    return remember { SheetCloser(state, scope) { close() } }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun rememberSheetWriter(core: Core, onClose: () -> Unit): SheetWriter {
    val state = rememberHuginSheetState()
    val scope = rememberCoroutineScope()
    val close by rememberUpdatedState(onClose)
    return remember(core) { SheetWriter(core, state, scope) { close() } }
}
