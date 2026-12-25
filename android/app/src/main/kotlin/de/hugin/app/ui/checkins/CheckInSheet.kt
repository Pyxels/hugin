package de.hugin.app.ui.checkins

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.updateTransition
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.MovingSteps
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.components.rememberHuginSheetState
import de.hugin.app.ui.habits.TimerControls
import de.hugin.app.ui.plan.DayOfPlan
import de.hugin.app.ui.plan.planDay
import de.hugin.app.ui.plan.rememberPlanChanges
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.CheckInMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.BridgeException
import de.hugin.bridge.CheckInAnswer
import de.hugin.bridge.CheckInPain
import de.hugin.bridge.CheckInPart
import de.hugin.bridge.CheckInSheet
import de.hugin.bridge.CheckInStep
import de.hugin.bridge.CoachReady
import de.hugin.bridge.Hugin
import de.hugin.bridge.Meal
import de.hugin.bridge.dayAt
import java.time.LocalDateTime
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/** Long enough for the second tap of a double tap, short enough to answer at once. */
private const val SETTLE_MILLIS = 200L

/** What the sheet shows, read for [step]. */
private data class Loaded(
    val sheet: CheckInSheet,
    val plan: DayOfPlan?,
    val question: CoachReady?,
    val step: CheckInStep?,
)

/**
 * Asks one question at a time. An answer is saved with its tap, then the core names the next step,
 * which goes to [onStep]; without one the sheet closes. [onAskCoach] is null without a key. A
 * [message] shows at the top, where it moves no answers.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CheckInSheet(
    core: Core,
    garmin: Garmin,
    timer: TimerControls,
    checkIn: CheckInOnDay,
    now: LocalDateTime,
    message: @Composable () -> Unit,
    onStep: (CheckInStep) -> Unit,
    onAddFood: (Meal) -> Unit,
    onAskCoach: ((CoachReady) -> Unit)?,
    onOpenPlate: () -> Unit,
    onClose: () -> Unit,
) {
    val (day, part, step, rating) = checkIn
    // The present step comes last.
    var seen by rememberSaveable { mutableStateOf(emptyList<CheckInStep>()) }
    val visited = if (step == null) seen else seen - step + step
    val today = dayAt(now)
    val loaded =
        core
            .query(day, part, visited, now) {
                val hasOffers = part == CheckInPart.MORNING && day == today
                Loaded(
                    it.checkInSheet(day, part, visited, now),
                    if (hasOffers) it.planDay(today, now) else null,
                    if (hasOffers) it.coachMorningQuestion(today) else null,
                    step,
                )
            }
            ?.value
    val sheet = loaded?.sheet
    val question = loaded?.question
    // Whether there was one to delete when the sheet opened. A face on the card begins it.
    var wasThere by rememberSaveable { mutableStateOf(if (rating == null) null else false) }
    if (wasThere == null) wasThere = sheet?.let { it.checkIn != null }
    val snackbar = remember { SnackbarHostState() }
    val changes = rememberPlanChanges(core, snackbar)
    val state = rememberHuginSheetState()
    val scroll = rememberScrollState()
    val scope = rememberCoroutineScope()
    var isWriting by remember { mutableStateOf(false) }
    var isDeleting by rememberSaveable { mutableStateOf(false) }
    var error by remember { mutableStateOf<BridgeException?>(null) }

    fun close() {
        scope.launch {
            // A drag can interrupt the animation; the sheet closes all the same.
            try {
                state.hide()
            } finally {
                onClose()
            }
        }
    }
    /** Stays blocked while it closes, so that nothing is saved twice. */
    fun goOn(onSaved: () -> Unit = {}, call: (Hugin) -> CheckInStep?) {
        if (isWriting) return
        isWriting = true
        error = null
        scope.launch {
            val next =
                try {
                    core.write(call)
                } catch (e: BridgeException) {
                    ensureActive()
                    error = e
                    isWriting = false
                    return@launch
                }
            ensureActive()
            onSaved()
            if (next == null) {
                close()
            } else {
                onStep(next)
                isWriting = false
            }
        }
    }
    LaunchedEffect(step) {
        seen = visited
        if (step == null) {
            goOn {
                if (rating == null) it.continueCheckIn(day, part, now)
                else it.answerCheckIn(day, part, CheckInAnswer.Rating(rating.toUByte()), now)
            }
        }
        scroll.scrollTo(0)
    }

    val questions = sheet?.steps.orEmpty()
    // The step they were read for, which the shown one is ahead of for a moment.
    val readStep = loaded?.step
    val position =
        if (readStep == CheckInStep.RESULT) questions.size else questions.indexOf(readStep)
    val hurts = sheet?.checkIn?.pain.let { it != null && it != CheckInPain.NONE }
    // The pain can be the first question, but its button stands with the rating.
    val previous =
        if (readStep == CheckInStep.PAIN && !hurts) CheckInStep.RATING
        else questions.getOrNull(position - 1)
    fun goBack() {
        if (previous == null || isWriting || readStep != step) return
        error = null
        onStep(previous)
    }

    val done =
        @Composable {
            Column(Modifier.ignoringTapsAfter(step, SETTLE_MILLIS)) {
                SnackbarHost(snackbar)
                // Just there when the sheet opens with the result.
                if (step != null) {
                    Appearing(step == CheckInStep.RESULT) {
                        MainButton(
                            stringResource(R.string.check_in_done),
                            ::close,
                            Modifier.padding(
                                start = Space.screen,
                                end = Space.screen,
                                bottom = Space.screen,
                            ),
                        )
                    }
                }
            }
        }
    HuginSheet(onClose, state, scroll, footer = done) {
        BackHandler(previous != null, ::goBack)
        val focus = LocalFocusManager.current
        // The keyboard belongs to the step that leaves.
        LaunchedEffect(step) { focus.clearFocus() }
        val steps = updateTransition(step, "steps")
        Column(
            Modifier.ignoringTapsAfter(step, SETTLE_MILLIS),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            Column {
                message()
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Space.gap),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.size(Space.touchTarget)) {
                        if (previous != null) {
                            RoundButton(
                                R.drawable.ic_back,
                                stringResource(R.string.back),
                                ::goBack,
                                color = Palette.track,
                            )
                        }
                    }
                    Progress(position, questions.size, Modifier.weight(1f))
                    RoundButton(
                        R.drawable.ic_close,
                        stringResource(R.string.check_in_close),
                        ::close,
                        color = Palette.track,
                    )
                }
            }
            if (day != today) {
                Text(
                    day.withWeekday(),
                    color = Palette.muted,
                    style = MaterialTheme.typography.titleSmall,
                )
            }
            Box(
                Modifier.semantics(mergeDescendants = true) {
                    heading()
                    // TalkBack says the next question by itself.
                    liveRegion = LiveRegionMode.Polite
                }
            ) {
                steps.MovingSteps {
                    Text(
                        stringResource(it.question(part, isToday = day == today)),
                        style = MaterialTheme.typography.headlineMedium,
                    )
                }
            }
            // Without a step there is nothing else to show it below.
            if (step == null) error?.let { ErrorText(it.text()) }
            // At the bottom, where the thumb is, and nearly as high for every question.
            steps.MovingSteps { step ->
                Column(
                    Modifier.fillMaxWidth().heightIn(min = CheckInMark.body),
                    verticalArrangement = Arrangement.spacedBy(Space.gap, Alignment.Bottom),
                ) {
                    if (sheet == null) return@Column
                    val onSkip = { goOn { it.passCheckInStep(day, part, step, now) } }
                    fun onAnswer(answer: CheckInAnswer) = goOn {
                        it.answerCheckIn(day, part, answer, now)
                    }
                    when (step) {
                        CheckInStep.RATING ->
                            RatingStep(
                                sheet.checkIn?.rating?.toInt(),
                                onRate = { onAnswer(CheckInAnswer.Rating(it.toUByte())) },
                                onNext = onSkip,
                                onDelete =
                                    { isDeleting = true }.takeIf {
                                        wasThere == true && sheet.checkIn != null
                                    },
                            ) {
                                if (part == CheckInPart.MORNING) {
                                    HurtButton(hurts) {
                                        if (!isWriting) onStep(CheckInStep.PAIN)
                                    }
                                }
                            }
                        CheckInStep.PAIN -> PainStep(sheet.checkIn?.pain, ::onAnswer, onSkip)
                        CheckInStep.PLACE ->
                            PlaceStep(sheet.places, sheet.checkIn?.place, ::onAnswer, onSkip)
                        CheckInStep.WEIGHT ->
                            WeightStep(
                                state,
                                sheet.weight,
                                isError = error != null,
                                onChange = { error = null },
                                ::onAnswer,
                                onSkip,
                            )
                        CheckInStep.AVOID -> AvoidStep(timer, sheet.avoid, day, onNext = onSkip)
                        CheckInStep.NOTES ->
                            NotesStep(
                                core,
                                day,
                                sheet.tags,
                                sheet.checkIn?.note.orEmpty(),
                                isLast = questions.lastOrNull() == step,
                            ) { ownTag, note, onSaved ->
                                goOn(onSaved) {
                                    if (ownTag != null) it.addCheckInTag(day, ownTag)
                                    it.answerCheckIn(day, part, CheckInAnswer.Note(note), now)
                                }
                            }
                        CheckInStep.OPEN ->
                            OpenStep(
                                core,
                                timer,
                                sheet,
                                day,
                                today,
                                onAddFood,
                                onOpenPlate,
                                onNext = onSkip,
                            )
                        CheckInStep.RESULT ->
                            ResultStep(
                                core,
                                garmin,
                                timer,
                                sheet,
                                loaded.plan,
                                changes,
                                if (question == null || onAskCoach == null) null
                                else ({ onAskCoach(question) }),
                                day,
                                today,
                            )
                    }
                    error?.let { ErrorText(it.text()) }
                }
            }
        }
    }
    if (isDeleting) {
        DeleteDialog(
            stringResource(
                when (part) {
                    CheckInPart.MORNING -> R.string.check_in_delete_morning
                    CheckInPart.EVENING -> R.string.check_in_delete_evening
                },
                day.withWeekday(),
            ),
            onDelete = {
                goOn {
                    it.deleteCheckIn(day, part)
                    null
                }
            },
            onClose = { isDeleting = false },
        )
    }
}

/** A dot for each of [count] questions, filled up to the one at [position]. */
@Composable
private fun Progress(position: Int, count: Int, modifier: Modifier) {
    val shown = (position + 1).coerceIn(0, count)
    val description = stringResource(R.string.check_in_progress, shown.toString(), count.toString())
    Row(
        modifier.clearAndSetSemantics {
            // The result is past the last question.
            if (position < count) contentDescription = description
        },
        horizontalArrangement = Arrangement.spacedBy(Space.tight, Alignment.CenterHorizontally),
    ) {
        repeat(count) {
            val color = if (it < shown) Palette.accent else Palette.track
            Box(Modifier.size(ChartMark.marker).background(color, CircleShape))
        }
    }
}
