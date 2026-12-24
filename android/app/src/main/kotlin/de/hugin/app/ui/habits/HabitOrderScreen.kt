package de.hugin.app.ui.habits

import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.zIndex
import androidx.core.view.HapticFeedbackConstantsCompat
import androidx.core.view.ViewCompat
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import java.time.LocalDate
import java.util.concurrent.atomic.AtomicInteger

/** The order of the habits in every list, changed by dragging. Each move is saved at once. */
@Composable
fun HabitOrderScreen(core: Core, today: LocalDate, onBack: () -> Unit) {
    val saved = remember { AtomicInteger() }
    val read =
        core
            .query(today) {
                // Counted first: a move saved while this reads comes with the next read.
                val moves = saved.get()
                ReadOrder(it.habitOrder(today), moves)
            }
            ?.value
    Scaffold { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Box(Modifier.padding(Space.screen)) {
                SubHeader(stringResource(R.string.habits_order_title), onBack)
            }
            if (read != null) {
                HabitsToOrder(read) { id, after ->
                    core.send {
                        it.moveHabit(id, after)
                        saved.incrementAndGet()
                    }
                }
            }
        }
    }
}

@Composable
private fun HabitsToOrder(read: ReadOrder, onMoved: (id: String, after: String?) -> Unit) {
    val scroll = rememberScrollState()
    val scope = rememberCoroutineScope()
    val gap = with(LocalDensity.current) { Space.gap.toPx() }
    val order = remember { HabitOrder(read, gap, scroll, scope, onMoved) }
    val isDragging = order.dragged != null
    LaunchedEffect(read, isDragging) {
        order.show(read)
        if (isDragging) order.scrollAtEdges()
    }
    // A gesture gets no cancel when the screen goes away under a finger held still.
    DisposableEffect(order) { onDispose { order.dragged?.let(order::drop) } }
    Column(
        Modifier.fillMaxSize()
            // Another finger would pull the list away under the dragged card.
            .verticalScroll(scroll, enabled = !isDragging)
            .padding(start = Space.screen, end = Space.screen, bottom = Space.screen),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        order.habits.forEachIndexed { place, habit ->
            key(habit.id) { HabitToOrder(habit, place, order) }
        }
    }
}

@Composable
private fun HabitToOrder(habit: OrderedHabit, place: Int, order: HabitOrder) {
    val view = LocalView.current
    val placeText = stringResource(R.string.habit_place, place + 1, order.habits.size)
    val up = stringResource(R.string.habit_move_up)
    val down = stringResource(R.string.habit_move_down)
    HuginCard(
        Modifier.zIndex(if (habit.isLifted) 1f else 0f)
            .onSizeChanged { habit.height = it.height }
            .graphicsLayer { translationY = habit.shift }
            .semantics(mergeDescendants = true) {
                stateDescription = placeText
                customActions =
                    listOfNotNull(
                        CustomAccessibilityAction(up) { order.step(habit, -1) }
                            .takeIf { place > 0 },
                        CustomAccessibilityAction(down) { order.step(habit, 1) }
                            .takeIf { place < order.habits.lastIndex },
                    )
            },
        contentPadding = PaddingValues(start = Space.card, end = Space.tight),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SmallIcon(habit.listed.icon.drawable)
            Text(
                habit.listed.name,
                Modifier.weight(1f).padding(vertical = Space.tight),
                style = MaterialTheme.typography.bodyLarge,
            )
            Box(
                Modifier.size(Space.touchTarget).pointerInput(order, habit) {
                    detectVerticalDragGestures(
                        onDragStart = {
                            if (order.lift(habit)) {
                                ViewCompat.performHapticFeedback(
                                    view,
                                    HapticFeedbackConstantsCompat.GESTURE_START,
                                )
                            }
                        },
                        onDragEnd = { order.drop(habit) },
                        // Where it is seen last.
                        onDragCancel = { order.drop(habit) },
                    ) { change, by ->
                        change.consume()
                        order.drag(habit, by)
                    }
                },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painterResource(R.drawable.ic_drag),
                    contentDescription = null,
                    Modifier.size(IconSize.large),
                    tint = if (habit.isLifted) Palette.accent else Palette.muted,
                )
            }
        }
    }
}
