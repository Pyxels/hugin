package de.hugin.app.ui.plan

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.components.QuietButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanDayAction
import de.hugin.bridge.PlanDayWorkout
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanWorkoutDraft

@get:StringRes
val PlanDayAction.label: Int
    get() =
        when (this) {
            PlanDayAction.MARK_DONE -> R.string.plan_did_it
            PlanDayAction.EASIER -> R.string.plan_easier
            PlanDayAction.MOVE -> R.string.plan_move
            PlanDayAction.SKIP -> R.string.plan_skip
            PlanDayAction.EDIT -> R.string.plan_edit
            PlanDayAction.REST -> R.string.plan_rest
            PlanDayAction.KEEP -> R.string.plan_keep
            PlanDayAction.STOP_MAKING_UP -> R.string.plan_undo_move
            PlanDayAction.UNSKIP -> R.string.undo
        }

/** What can be done with the only workout of a day, below everything else. */
@Composable
fun ActionBar(workout: PlanDayWorkout, easier: PlanWorkoutDraft?, actions: TrainingActions) {
    Surface(color = Palette.surface, shadowElevation = Space.lift) {
        ActionButtons(
            workout,
            easier,
            actions.changes,
            onMove = { actions.onSheet(TrainingSheet.Move(workout.workout.id)) },
            Modifier.navigationBarsPadding()
                .padding(horizontal = Space.screen, vertical = Space.gap),
            onEdit = { actions.onOpen(TrainingPage.EditDate(workout.workout.id)) },
        )
    }
}

/** Beside each other, or below each other for a large font. */
@Composable
fun ActionButtons(
    workout: PlanDayWorkout,
    easier: PlanWorkoutDraft?,
    changes: PlanChanges,
    onMove: () -> Unit,
    modifier: Modifier = Modifier,
    onEdit: () -> Unit = {},
) {
    val main = workout.main
    val button =
        @Composable { action: PlanDayAction, size: Modifier ->
            QuietButton(
                stringResource(action.label),
                {
                    when (action) {
                        PlanDayAction.MOVE -> onMove()
                        PlanDayAction.EDIT -> onEdit()
                        else -> changes.act(action, workout.workout)
                    }
                },
                size,
                about =
                    easier
                        ?.takeIf { action == PlanDayAction.EASIER && main == action }
                        ?.sizeInside(),
                isMain = action == main,
                enabled = !changes.isWriting,
            )
        }
    // Another one is under the finger afterwards, or the same would act on what it just made.
    val guarded = modifier.ignoringTapsAfter(workout to changes.isWriting, SETTLE_MILLIS)
    if (isLargeFont()) {
        Column(guarded, verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            workout.actions.forEach { button(it, Modifier.fillMaxWidth()) }
        }
    } else {
        Row(
            guarded.height(IntrinsicSize.Min),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            workout.actions.forEach { button(it, Modifier.weight(1f).fillMaxHeight()) }
        }
    }
}

/** 50 min, easy */
@Composable
fun PlanWorkoutDraft.sizeInside(): String =
    listOfNotNull(
            minutes?.let { PlanNumber.WORKOUT_MINUTES.valueText(it) },
            stringResource(if (isHard) R.string.plan_hard else R.string.plan_easy).inside(),
        )
        .joinToString()
