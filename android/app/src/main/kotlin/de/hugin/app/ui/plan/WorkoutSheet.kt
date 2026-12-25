package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.Loaded
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.LineButton
import de.hugin.app.ui.components.PillButton
import de.hugin.app.ui.components.QuietButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.SplitBar
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.components.rememberSheetCloser
import de.hugin.app.ui.health.icon
import de.hugin.app.ui.long
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanByHand
import de.hugin.bridge.PlanCorrection
import de.hugin.bridge.PlanDayAction
import de.hugin.bridge.PlanDayWorkout
import de.hugin.bridge.PlanMeasure
import de.hugin.bridge.PlanOutcome
import de.hugin.bridge.PlanWorkoutDraft
import de.hugin.bridge.PlanWorkoutLinks
import de.hugin.bridge.dayAt
import java.time.LocalDate
import java.time.LocalDateTime

/**
 * What a sheet starts with. It stays while the sheet is open, for the sheet closes as it was. One
 * that is gone closes it.
 */
@Composable
fun <T : Any> Loaded<out T?>?.start(onClose: () -> Unit): T? {
    var start by remember { mutableStateOf<T?>(null) }
    if (start == null) start = this?.value
    val isGone = this != null && value == null
    LaunchedEffect(isGone) { if (isGone) onClose() }
    return start
}

private data class OpenWorkout(
    val day: PlanDayWorkout,
    val links: PlanWorkoutLinks?,
    val easier: PlanWorkoutDraft?,
)

/** All about the workout [id] of [day]: its size and note, what was done, and what can be done. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WorkoutSheet(
    core: Core,
    id: String,
    day: LocalDate,
    now: LocalDateTime,
    actions: TrainingActions,
    onClose: () -> Unit,
) {
    val today = dayAt(now)
    val loaded =
        core.query(id, now) { hugin ->
            val workouts = hugin.planTraining(day, now)?.day?.workouts.orEmpty()
            workouts
                .find { it.workout.id == id }
                ?.let {
                    OpenWorkout(
                        it,
                        hugin.planWorkoutLinks(id, today),
                        if (PlanDayAction.EASIER in it.actions) hugin.easier(id, today) else null,
                    )
                }
        }
    val start = loaded.start(onClose) ?: return
    val (shown, links, easier) = loaded?.value ?: start
    val workout = shown.workout
    val closer = rememberSheetCloser(onClose)
    HuginSheet(onClose, closer.state) {
        WorkoutHead(
            workout,
            day.sheetTitle(today),
            isDone = false,
            end = {
                PillButton(
                    stringResource(R.string.plan_edit),
                    icon = R.drawable.ic_pencil,
                    color = Palette.ground,
                ) {
                    closer.close {
                        actions.onOpen(
                            if (workout.race == null) TrainingPage.EditWorkout(id)
                            else TrainingPage.EditDate(id)
                        )
                    }
                }
            },
        )
        if (links == null) {
            workout.draft.note?.let { NoteBox(it) }
            return@HuginSheet
        }
        val done = links.outcome as? PlanOutcome.Done
        if (done != null) DoneText(done.word())
        else {
            shown.outcomeText()?.let { Text(it, style = MaterialTheme.typography.titleMedium) }
            MissedTime(shown)
            Facts(workout.draft, MaterialTheme.typography.headlineSmall)
        }
        if (links.measures.isNotEmpty()) {
            links.measures.forEach { Measure(it) }
            Caption(stringResource(R.string.plan_line_is_plan))
        } else if (done != null) {
            Facts(workout.draft, MaterialTheme.typography.headlineSmall)
        }
        workout.added?.text()?.let { About(it) }
        workout.plannedText()?.let { About(it) }
        workout.draft.note?.takeIf { !workout.isEased }?.let { NoteBox(it) }
        // Edit stands at the top.
        val tiles = shown.copy(actions = shown.actions - PlanDayAction.EDIT)
        if (tiles.actions.isNotEmpty()) {
            Tiles(
                tiles,
                about = {
                    when (it) {
                        PlanDayAction.EASIER -> easier?.sizeInside()
                        PlanDayAction.MOVE -> stringResource(R.string.plan_move_about)
                        PlanDayAction.SKIP ->
                            if (day == today) stringResource(R.string.plan_skip_about) else null
                        else -> null
                    }
                },
                enabled = !actions.changes.isWriting,
                onAct = {
                    // Once, for the sheet is there for a moment longer.
                    closer.close {
                        if (it == PlanDayAction.MOVE) actions.onSheet(TrainingSheet.Move(id))
                        else actions.changes.act(it, workout)
                    }
                },
            )
        }
        Links(links, PlanDayAction.MARK_DONE in shown.actions, actions) {
            actions.changes.correct(id, it)
        }
    }
}

/** Today, Thursday or Saturday, 27 February */
@Composable
private fun LocalDate.sheetTitle(today: LocalDate): String =
    if (this == today) stringResource(R.string.plan_today, long()) else dayTitle(today)

@Composable
fun DoneText(text: String, modifier: Modifier = Modifier) {
    Row(
        modifier,
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CircleIcon(
            R.drawable.ic_check,
            IconSize.circle,
            color = Palette.accent,
            tint = Palette.onAccent,
        )
        Text(text, style = MaterialTheme.typography.titleMedium)
    }
}

@Composable
private fun NoteBox(note: String) {
    Row(
        Modifier.fillMaxWidth()
            .background(Palette.ground, MaterialTheme.shapes.small)
            .padding(Space.card),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        Icon(
            painterResource(R.drawable.ic_note),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = Palette.muted,
        )
        Text(note, style = MaterialTheme.typography.bodyLarge)
    }
}

/** 57 min of 55 min, with a line at the plan. */
@Composable
fun Measure(measure: PlanMeasure) {
    Column(
        Modifier.padding(top = Space.tight),
        verticalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        StartAndEnd(
            Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
            end = {
                ValueOf(
                    measure.number.valueText(measure.done),
                    stringResource(R.string.plan_of, measure.number.valueText(measure.planned)),
                )
            },
        ) {
            Label(stringResource(measure.number.label))
        }
        SplitBar(
            listOf(measure.doneShare to Palette.accent),
            ChartMark.barLarge,
            mark = measure.plannedShare,
        )
    }
}

/** A number at the end of a line, and what it is of. */
@Composable
fun ValueOf(value: String, of: String) {
    Row(
        Modifier.padding(start = Space.gap),
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
    ) {
        Text(value, Modifier.alignByBaseline(), style = MaterialTheme.typography.titleMedium)
        Text(
            of,
            Modifier.alignByBaseline(),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
    }
}

@get:DrawableRes
private val PlanDayAction.icon: Int
    get() =
        when (this) {
            PlanDayAction.MARK_DONE -> R.drawable.ic_check
            PlanDayAction.EASIER -> R.drawable.ic_arrow_down
            PlanDayAction.MOVE -> R.drawable.ic_arrow_right
            PlanDayAction.SKIP,
            PlanDayAction.REST -> R.drawable.ic_none
            PlanDayAction.EDIT -> R.drawable.ic_pencil
            PlanDayAction.KEEP -> R.drawable.ic_run
            PlanDayAction.STOP_MAKING_UP,
            PlanDayAction.UNSKIP -> R.drawable.ic_back
        }

/** What can be done with the workout, as large buttons. */
@Composable
private fun Tiles(
    workout: PlanDayWorkout,
    about: @Composable (PlanDayAction) -> String?,
    enabled: Boolean,
    onAct: (PlanDayAction) -> Unit,
) {
    val tile =
        @Composable { action: PlanDayAction, modifier: Modifier ->
            Surface(
                { onAct(action) },
                modifier,
                enabled,
                shape = MaterialTheme.shapes.small,
                color = Palette.ground,
            ) {
                Column(
                    Modifier.padding(horizontal = Space.tight, vertical = Space.card),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(Space.tight),
                ) {
                    Icon(
                        painterResource(action.icon),
                        contentDescription = null,
                        Modifier.size(IconSize.large),
                        tint = Palette.accent,
                    )
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(
                            stringResource(action.label),
                            textAlign = TextAlign.Center,
                            style = MaterialTheme.typography.bodyLarge,
                        )
                        about(action)?.let {
                            Text(
                                it,
                                color = Palette.muted,
                                textAlign = TextAlign.Center,
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                    }
                }
            }
        }
    val guarded = Modifier.ignoringTapsAfter(workout to enabled, SETTLE_MILLIS)
    if (isLargeFont()) {
        Column(guarded, verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            workout.actions.forEach { tile(it, Modifier.fillMaxWidth()) }
        }
    } else {
        Row(
            guarded.height(IntrinsicSize.Min),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            workout.actions.forEach { tile(it, Modifier.weight(1f).fillMaxHeight()) }
        }
    }
}

/** What completes the workout, and how to put that right, which is written at once. */
@Composable
private fun Links(
    links: PlanWorkoutLinks,
    hasButton: Boolean,
    actions: TrainingActions,
    onCorrect: (PlanCorrection) -> Unit,
) {
    val done = (links.outcome as? PlanOutcome.Done)?.activity
    val byHand = links.byHand
    var isLinking by rememberSaveable { mutableStateOf(false) }
    Column(
        // Each correction puts its opposite or the next one in its place.
        Modifier.ignoringTapsAfter(Triple(done?.id, byHand, links.canBeMarked), SETTLE_MILLIS),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        if (links.canBeMarked && !hasButton && byHand !is PlanByHand.Done) {
            QuietButton(
                stringResource(R.string.plan_did_it),
                { onCorrect(PlanCorrection.Mark) },
                Modifier.fillMaxWidth(),
            )
        }
        if (byHand is PlanByHand.Done) {
            QuietButton(
                stringResource(R.string.plan_not_done),
                { onCorrect(PlanCorrection.Unmark) },
                Modifier.fillMaxWidth(),
            )
        }
        if (done != null || links.choices.isNotEmpty()) {
            Surface(
                { isLinking = !isLinking },
                enabled = done != null || links.choices.isNotEmpty(),
                shape = MaterialTheme.shapes.small,
                color = Palette.ground,
            ) {
                Row(
                    Modifier.fillMaxWidth().padding(Space.card),
                    horizontalArrangement = Arrangement.spacedBy(Space.gap),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        painterResource(R.drawable.ic_pulse),
                        contentDescription = null,
                        Modifier.size(IconSize.large),
                        tint = Palette.accent,
                    )
                    Column(Modifier.weight(1f)) {
                        Text(
                            done?.let { stringResource(R.string.plan_from_watch, it.title()) }
                                ?: stringResource(R.string.plan_link),
                            style = MaterialTheme.typography.bodyLarge,
                        )
                        Caption(
                            stringResource(
                                if (done == null) R.string.plan_link_about
                                else R.string.plan_link_other
                            )
                        )
                    }
                    Chevron()
                }
            }
        }
        Column {
            Appearing(isLinking) {
                links.choices.forEach { choice ->
                    val activity = choice.activity
                    IconRow(
                        activity.sport.icon(),
                        onClick = {
                            isLinking = false
                            onCorrect(PlanCorrection.Link(activity.id))
                        },
                    ) {
                        Text(activity.title(), style = MaterialTheme.typography.bodyLarge)
                        val about =
                            listOf(activity.day.shortWithWeekday()) +
                                activity.sizes() +
                                listOfNotNull(
                                    if (choice.isTaken) stringResource(R.string.plan_link_taken)
                                    else null
                                )
                        Caption(about.joinToString(DOT))
                    }
                }
                done?.let {
                    LineButton(
                        stringResource(R.string.plan_unlink),
                        {
                            isLinking = false
                            onCorrect(PlanCorrection.Unlink(it.id))
                        },
                        Modifier.fillMaxWidth(),
                    )
                }
                if (links.isCorrected) {
                    LineButton(
                        stringResource(R.string.plan_match_again),
                        {
                            isLinking = false
                            onCorrect(PlanCorrection.Automatic)
                        },
                        Modifier.fillMaxWidth(),
                    )
                }
            }
        }
        done?.let { ClimbButton(it) { actions.onSheet(TrainingSheet.Climb(it.id)) } }
    }
}
