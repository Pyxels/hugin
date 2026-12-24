package de.hugin.app.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import de.hugin.app.ui.theme.Space
import kotlinx.coroutines.delay

private const val SETTLE_MILLIS = 400L

/**
 * The cards of a screen below ones that go once they are answered: [answerable], null for one that
 * is not there. When these change, the others move up under the finger, so taps are ignored for a
 * moment: a double tap must not reach the next card.
 */
@Composable
fun CardsBelow(answerable: List<Any?>, content: @Composable ColumnScope.() -> Unit) {
    Column(
        Modifier.ignoringTapsAfter(answerable, SETTLE_MILLIS),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
        content = content,
    )
}

/** Ignores taps for [millis] after [key] changes, for another button may be under the finger. */
@Composable
fun Modifier.ignoringTapsAfter(key: Any?, millis: Long): Modifier {
    var settled by remember { mutableStateOf(key) }
    LaunchedEffect(key) {
        delay(millis)
        settled = key
    }
    return ignoringTaps(settled != key)
}

@Composable
internal fun Modifier.ignoringTaps(isIgnoring: Boolean): Modifier {
    val ignores by rememberUpdatedState(isIgnoring)
    return pointerInput(Unit) {
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                if (ignores) event.changes.forEach { it.consume() }
            }
        }
    }
}
