package de.hugin.app.ui.components

import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.SeekableTransitionState
import androidx.compose.animation.core.Transition
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.rememberTransition
import androidx.compose.animation.core.updateTransition
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.rememberLifecycleOwner
import de.hugin.app.ui.theme.Motion
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** One and the same for every value. `Unit` would be another key after each start of the app. */
private const val ALWAYS = 0

/** What is on its way out only looks as if it were there. */
@Composable
private fun Modifier.leaving(isLeaving: Boolean): Modifier =
    ignoringTaps(isLeaving).then(if (isLeaving) Modifier.clearAndSetSemantics {} else Modifier)

/** Details that unfold and fold, with [above] over each of them. */
@Composable
fun Appearing(isShown: Boolean, above: Dp = 0.dp, content: @Composable ColumnScope.() -> Unit) =
    Appearing(Unit.takeIf { isShown }, above) { content() }

/**
 * [content] while there is a [value]: it fades and opens, and closes as it was. A value with
 * another [id] takes its place; for ids see [MovingScreens]. The spaces [above] and [below] come
 * and go with it, so it must not be the direct child of a column with spaces.
 */
@Composable
fun <T : Any> Appearing(
    value: T?,
    above: Dp = 0.dp,
    below: Dp = 0.dp,
    id: (T) -> Any = { ALWAYS },
    content: @Composable ColumnScope.(T) -> Unit,
) = updateTransition(value, "appearing").Appearing(above, below, id, content)

@Composable
private fun <T : Any> Transition<T?>.Appearing(
    above: Dp,
    below: Dp,
    id: (T) -> Any,
    content: @Composable ColumnScope.(T) -> Unit,
) {
    AnimatedContent(
        transitionSpec = {
            fadeIn(Motion.quick()) togetherWith
                fadeOut(Motion.quick()) using
                SizeTransform { _, _ ->
                    Motion.change()
                }
        },
        contentKey = { it?.let(id) },
    ) { shown ->
        if (shown == null) {
            // As wide as the content, for only the height to change.
            Spacer(Modifier.fillMaxWidth())
        } else {
            Column(
                Modifier.leaving(transition.targetState != EnterExitState.Visible)
                    .fillMaxWidth()
                    .padding(top = above, bottom = below),
                verticalArrangement = Arrangement.spacedBy(above),
            ) {
                content(shown)
            }
        }
    }
}

private class MovingRow<T : Any>(val id: Any, start: T?) {
    val state = MutableTransitionState(start)
}

/** [items] below each other, with [above] over each. One that comes opens, one that goes closes. */
@Composable
fun <T : Any> MovingRows(
    items: List<T>,
    id: (T) -> Any,
    above: Dp = 0.dp,
    content: @Composable (T) -> Unit,
) {
    val here = items.associateBy(id)
    var rows by remember { mutableStateOf(items.map { MovingRow(id(it), it) }) }
    val old = rows.filter { it.id in here || it.state.currentState != null }
    val next =
        here.keys.mapTo(mutableListOf()) { key ->
            old.find { it.id == key } ?: MovingRow<T>(key, null)
        }
    // One that goes keeps its place behind the one before it.
    old.forEachIndexed { i, row ->
        if (row.id !in here) next.add(next.indexOf(old.getOrNull(i - 1)) + 1, row)
    }
    if (rows != next) rows = next
    Column {
        next.forEach { row ->
            key(row.id) {
                row.state.targetState = here[row.id]
                rememberTransition(row.state, "row").Appearing(above, 0.dp, { ALWAYS }) {
                    content(it)
                }
            }
        }
    }
}

/** For the rows of a lazy list with keys. */
fun Modifier.movingRow(scope: LazyItemScope): Modifier =
    with(scope) { animateItem(Motion.quick(), Motion.change(), Motion.quick()) }

/**
 * For a lazy list that goes over to another [subject]: it stays where it was scrolled, and its rows
 * only move while the subject is the same, for a new state knows no rows to move.
 */
@Composable
fun rememberMovingListState(subject: Any): LazyListState {
    val last = remember { arrayOfNulls<LazyListState>(1) }
    val state =
        rememberSaveable(subject, saver = LazyListState.Saver) {
            Snapshot.withoutReadObservation {
                last[0]?.let {
                    LazyListState(it.firstVisibleItemIndex, it.firstVisibleItemScrollOffset)
                } ?: LazyListState()
            }
        }
    SideEffect { last[0] = state }
    return state
}

private const val SLIDE_PART = 8

/** The next comes from the end with [direction] 1 and from the start with -1. */
private fun slide(direction: Int, delay: Int = 0): ContentTransform =
    slideInHorizontally(Motion.change(delay)) { direction * it / SLIDE_PART } +
        fadeIn(Motion.quick(delay)) togetherWith
        slideOutHorizontally(Motion.change(delay)) { -direction * it / SLIDE_PART } +
            fadeOut(Motion.quick(delay))

/** The next fades in over the last, so what both show stays as it is. */
private val fade: ContentTransform
    get() = fadeIn(Motion.quick()) togetherWith fadeOut(Motion.quick(), targetAlpha = 1f)

/** A screen or step. While it [isLeaving] it reads nothing new and gets no Back. */
@Composable
private fun Leaving(isLeaving: Boolean, modifier: Modifier, content: @Composable () -> Unit) {
    val owner =
        rememberLifecycleOwner(if (isLeaving) Lifecycle.State.CREATED else Lifecycle.State.RESUMED)
    CompositionLocalProvider(LocalLifecycleOwner provides owner) {
        Box(modifier.leaving(isLeaving)) { content() }
    }
}

/**
 * The steps of something, one after the other. The answer to the last one shows for a moment before
 * the next slides in, and Back goes the other way at once. The first is just there.
 */
@Composable
fun <S : Comparable<S>> Transition<S?>.MovingSteps(content: @Composable (S) -> Unit) {
    AnimatedContent(
        transitionSpec = {
            val from = initialState
            val to = targetState
            when {
                from == null || to == null ->
                    EnterTransition.None togetherWith ExitTransition.None using null
                to > from ->
                    slide(1, Motion.MARK) using
                        SizeTransform(clip = false) { _, _ ->
                            Motion.change(Motion.MARK)
                        }
                else -> slide(-1) using SizeTransform(clip = false) { _, _ -> Motion.change() }
            }
        }
    ) { shown ->
        Leaving(transition.targetState != EnterExitState.Visible, Modifier.fillMaxWidth()) {
            if (shown != null) content(shown)
        }
    }
}

/**
 * Shows [screen] and moves to the next one in the [direction] between them, as in [slide]. Back
 * leads to the [previous] one with [onBack], and its gesture shows that one meanwhile; without one
 * Back is not for these screens. Screens are the same with the same [id]. What they save is found
 * by its hash after Android ended the app, so it has to be a string, a number, a plain enum or a
 * day.
 */
@Composable
fun <S : Any> MovingScreens(
    screen: S,
    previous: S?,
    onBack: () -> Unit,
    id: (S) -> Any,
    direction: (from: S, to: S) -> Int,
    content: @Composable (S) -> Unit,
) {
    val state = remember { SeekableTransitionState(screen) }
    val focus = LocalFocusManager.current
    var peeked by remember { mutableStateOf<S?>(null) }
    var cancelled by remember { mutableIntStateOf(0) }
    LaunchedEffect(screen, cancelled) {
        // The keyboard belongs to the screen that leaves.
        if (state.targetState != screen) focus.clearFocus()
        if (state.currentState != screen || state.targetState == screen) state.animateTo(screen)
        else {
            // On its way elsewhere: the same way back.
            animate(state.fraction, 0f, animationSpec = Motion.change()) { fraction, _ ->
                launch { state.seekTo(fraction) }
            }
            state.snapTo(screen)
        }
    }
    PredictiveBackHandler(previous != null) { gesture ->
        try {
            gesture.collect {
                peeked = previous
                if (previous != null) state.seekTo(it.progress, previous)
            }
            onBack()
        } catch (e: CancellationException) {
            cancelled++
            throw e
        } finally {
            peeked = null
        }
    }
    // The last screen takes taps until the next is there: in between they would hit nothing.
    val open = if (state.currentState == screen) screen else state.targetState
    rememberTransition(state, "screens").AnimatedContent(
        Modifier.fillMaxSize(),
        transitionSpec = {
            val direction = direction(initialState, targetState)
            (if (direction == 0) fade else slide(direction)) using null
        },
        contentKey = id,
    ) { shown ->
        Leaving(shown != open && shown != peeked, Modifier.fillMaxSize()) { content(shown) }
    }
}

/** [content], or while it [isOpen] a [screen] over it that Back closes. */
@Composable
fun ScreenOver(
    isOpen: Boolean,
    onClose: () -> Unit,
    screen: @Composable () -> Unit,
    content: @Composable () -> Unit,
) =
    MovingScreens(
        isOpen,
        previous = false.takeIf { isOpen },
        onClose,
        id = { it },
        direction = { _, opens -> if (opens) 1 else -1 },
    ) {
        if (it) screen() else content()
    }
