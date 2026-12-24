package de.hugin.app.ui.habits

import androidx.compose.animation.core.animate
import androidx.compose.foundation.ScrollState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import de.hugin.app.ui.theme.Motion
import de.hugin.bridge.ListedHabit
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/**
 * From half its height before an edge on, a dragged card scrolls the list by this many times how
 * far it is past that, a second.
 */
private const val EDGE_SPEED = 10f
private const val NANOS = 1e9f

/** The habits as they were read, after [moves] moves of this screen had been saved. */
class ReadOrder(val habits: List<ListedHabit>, val moves: Int)

class OrderedHabit(listed: ListedHabit) {
    val id = listed.id
    var listed by mutableStateOf(listed)
    var height = 0

    /** How far from its place it is drawn. */
    var shift by mutableFloatStateOf(0f)

    /** From the start of a drag until it has come to rest. */
    var isLifted by mutableStateOf(false)
    var settling: Job? = null
}

/**
 * The habits below each other, [gap] apart, while they are put in order. A card changes its place
 * and its [OrderedHabit.shift] at once, so it stays where it is seen and moves from there.
 */
class HabitOrder(
    read: ReadOrder,
    private val gap: Float,
    private val scroll: ScrollState,
    private val scope: CoroutineScope,
    private val onMoved: (id: String, after: String?) -> Unit,
) {
    var habits by mutableStateOf(read.habits.map(::OrderedHabit))
        private set

    var dragged by mutableStateOf<OrderedHabit?>(null)
        private set

    private var draggedFrom: String? = null
    /** How far the finger is from where it began. */
    private var pulled = 0f
    private var moves = 0
    private var revealing: Job? = null

    /** Takes over what was read, unless it is from before the last move or one is being made. */
    fun show(read: ReadOrder) {
        if (dragged != null || read.moves != moves) return
        val known = habits.associateBy { it.id }
        habits =
            read.habits.map { listed ->
                known[listed.id]?.also { it.listed = listed } ?: OrderedHabit(listed)
            }
    }

    /** False while another one is dragged. */
    fun lift(habit: OrderedHabit): Boolean {
        if (dragged != null) return false
        habit.settling?.cancel()
        revealing?.cancel()
        habit.isLifted = true
        dragged = habit
        draggedFrom = before(habit)
        pulled = 0f
        return true
    }

    fun drag(habit: OrderedHabit, by: Float) {
        if (dragged !== habit) return
        pulled += by
        carry(habit, by)
    }

    fun drop(habit: OrderedHabit) {
        if (dragged !== habit) return
        dragged = null
        settle(habit)
        save(habit, draggedFrom)
        reveal(habit)
    }

    /** One place up with -1 and down with 1. False if there is none. */
    fun step(habit: OrderedHabit, step: Int): Boolean {
        if (dragged != null) return false
        val next = habits.getOrNull(habits.indexOf(habit) + step) ?: return false
        val from = before(habit)
        swap(habit, next, step)
        settle(habit)
        settle(next)
        save(habit, from)
        reveal(habit)
        return true
    }

    /** Scrolls while the dragged card is pulled to an edge, and takes it along. */
    suspend fun scrollAtEdges() {
        var last = withFrameNanos { it }
        while (true) {
            withFrameNanos { now ->
                val seconds = (now - last) / NANOS
                last = now
                val habit = dragged ?: return@withFrameNanos
                val top = top(habit) + habit.shift - scroll.value
                val bottom = top + habit.height
                val edge = habit.height / 2f
                val end = scroll.viewportSize - edge
                val over =
                    when {
                        pulled < 0 && top < edge -> maxOf(top - edge, -habit.height.toFloat())
                        pulled > 0 && bottom > end -> minOf(bottom - end, habit.height.toFloat())
                        else -> return@withFrameNanos
                    }
                carry(habit, scroll.dispatchRawDelta(over * EDGE_SPEED * seconds))
            }
        }
    }

    /** Moves a card, which changes places with the next once it is half way over it. */
    private fun carry(habit: OrderedHabit, by: Float) {
        habit.shift += by
        while (true) {
            val step = if (habit.shift < 0) -1 else 1
            val next = habits.getOrNull(habits.indexOf(habit) + step) ?: return
            if (abs(habit.shift) <= (next.height + gap) / 2) return
            swap(habit, next, step)
            settle(next)
        }
    }

    /** [next] is one [step] from [habit]. Both stay where they are seen. */
    private fun swap(habit: OrderedHabit, next: OrderedHabit, step: Int) {
        habits = habits.map {
            when (it) {
                habit -> next
                next -> habit
                else -> it
            }
        }
        habit.shift -= step * (next.height + gap)
        next.shift += step * (habit.height + gap)
    }

    private fun settle(habit: OrderedHabit) {
        habit.settling?.cancel()
        habit.settling = scope.launch {
            animate(habit.shift, 0f, animationSpec = Motion.change()) { shift, _ ->
                habit.shift = shift
            }
            habit.isLifted = false
        }
    }

    private fun save(habit: OrderedHabit, from: String?) {
        val after = before(habit)
        if (after == from) return
        moves++
        onMoved(habit.id, after)
    }

    /** Scrolls until the place of [habit] can be seen. */
    private fun reveal(habit: OrderedHabit) {
        val top = top(habit)
        val end = top + habit.height - scroll.viewportSize
        val target = if (top < scroll.value) top else maxOf(end, scroll.value.toFloat())
        revealing?.cancel()
        revealing = scope.launch { scroll.animateScrollTo(target.toInt(), Motion.change()) }
    }

    /** The id of the habit above [habit]. */
    private fun before(habit: OrderedHabit): String? =
        habits.getOrNull(habits.indexOf(habit) - 1)?.id

    /** Where the place of [habit] begins in the list. */
    private fun top(habit: OrderedHabit): Float =
        habits.takeWhile { it !== habit }.map { it.height + gap }.sum()
}
