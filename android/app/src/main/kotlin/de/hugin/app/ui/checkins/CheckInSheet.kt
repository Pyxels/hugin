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
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.MovingSteps
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.components.rememberHuginSheetState
import de.hugin.app.ui.habits.TimerControls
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
import de.hugin.bridge.CheckInPart
import de.hugin.bridge.CheckInStep
import de.hugin.bridge.Hugin
import de.hugin.bridge.Meal
import java.time.LocalDateTime
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/** Long enough for the second tap of a double tap, short enough to answer at once. */
private const val SETTLE_MILLIS = 200L

/**
 * Asks one question at a time. An answer is saved with its tap, then the core names the next step,
 * which goes to [onStep]; without one the sheet closes. A [message] shows at the top, where it
 * moves no answers.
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
    onOpenPlate: () -> Unit,
    onClose: () -> Unit,
) {
    val (day, part, step) = checkIn
    val today = now.toLocalDate()
    val loaded =
        core
            .query(day, part, now) {
                val hasOffers = part == CheckInPart.MORNING && day == today
                it.checkInSheet(day, part, now) to if (hasOffers) it.planDay(today, now) else null
            }
            ?.value
    val sheet = loaded?.first
    val snackbar = remember { SnackbarHostState() }
    val changes = rememberPlanChanges(core, snackbar)
    val state = rememberHuginSheetState()
    val scroll = rememberScrollState()
    val scope = rememberCoroutineScope()
    var isWriting by remember { mutableStateOf(false) }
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
    fun goOn(call: (Hugin) -> CheckInStep?) {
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
            if (next == null) {
                close()
            } else {
                onStep(next)
                isWriting = false
            }
        }
    }
    LaunchedEffect(step) {
        if (step == null) goOn { it.continueCheckIn(day, part, now) }
        scroll.scrollTo(0)
    }

    // One that is done while it is shown stays.
    val questions =
        sheet?.steps.orEmpty().let {
            if (step == null || step == CheckInStep.RESULT || step in it) it
            else (it + step).sorted()
        }
    val position = if (step == CheckInStep.RESULT) questions.size else questions.indexOf(step)
    val previous = questions.getOrNull(position - 1)
    fun goBack() {
        if (previous == null || isWriting) return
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
                            )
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
                        CheckInStep.TAGS ->
                            TagsStep(core, day, sheet.tags) { typed ->
                                goOn {
                                    if (typed != null) it.addCheckInTag(day, typed)
                                    it.passCheckInStep(day, part, step, now)
                                }
                            }
                        CheckInStep.AVOID -> AvoidStep(timer, sheet.avoid, day, onNext = onSkip)
                        CheckInStep.NOTE ->
                            NoteStep(core, day, sheet.checkIn?.note.orEmpty(), ::onAnswer)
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
                                loaded.second,
                                changes,
                                day,
                                today,
                            )
                    }
                    error?.let { ErrorText(it.text()) }
                }
            }
        }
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
