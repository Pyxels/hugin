package de.hugin.app.ui.plan

import android.content.res.Resources
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalResources
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.duration
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanChange
import de.hugin.bridge.PlanCorrection
import de.hugin.bridge.PlanDayAction
import de.hugin.bridge.PlanPreview
import de.hugin.bridge.PlanTypicalWeekDraft
import de.hugin.bridge.PlanWeekChange
import de.hugin.bridge.PlanWorkout
import java.time.LocalDate
import kotlin.coroutines.coroutineContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

/** A usual week [before] and [after] a change. */
class PlanTypicalChange(val before: PlanTypicalWeekDraft, val after: PlanTypicalWeekDraft)

/** A change of several days, shown before and after until it is saved. */
class ProposedChange(
    val change: PlanChange,
    val title: String,
    /** What was done once it is made. */
    val name: String,
    val preview: PlanPreview,
    /** The usual week, when it is that what changes. */
    val typical: PlanTypicalChange?,
    /** What else it does. */
    val about: String?,
    val onSaved: () -> Unit,
)

/** Makes changes of the plan, one at a time, and offers to undo each on the [snackbar]. */
class PlanChanges(
    private val core: Core,
    private val scope: CoroutineScope,
    private val snackbar: SnackbarHostState,
    val texts: Resources,
) {
    /** Waits for Save. */
    var proposed by mutableStateOf<ProposedChange?>(null)
    var isWriting by mutableStateOf(false)
        private set

    /** Makes it at once. The [message] says what is different now, and [name] what was done. */
    fun make(
        change: PlanChange,
        message: String,
        onError: (BridgeException) -> Unit = core::fail,
        name: String = message,
        onDone: () -> Unit = {},
    ) =
        whileWriting(onError) {
            val undo = core.write { it.changePlan(change, name, LocalDate.now()) }
            coroutineContext.ensureActive()
            onDone()
            undo?.let { offer(it, message) }
        }

    /** What a button of a [workout] does, but for moving and editing it. */
    fun act(action: PlanDayAction, workout: PlanWorkout) {
        val id = workout.id
        val title = workout.race ?: texts.getString(workout.titleId())
        when (action) {
            PlanDayAction.MOVE,
            PlanDayAction.EDIT -> {}
            PlanDayAction.KEEP -> core.send { it.keepPlanToday(LocalDate.now()) }
            PlanDayAction.EASIER ->
                make(PlanChange.MakeEasier(id), texts.getString(R.string.plan_made_easier, title))
            PlanDayAction.SKIP,
            PlanDayAction.REST ->
                make(PlanChange.SkipWorkout(id), texts.getString(R.string.plan_made_skipped, title))
            PlanDayAction.MARK_DONE ->
                make(
                    PlanChange.CorrectWorkout(id, PlanCorrection.Mark),
                    texts.getString(R.string.plan_made_done, title),
                )
            PlanDayAction.UNSKIP ->
                make(
                    PlanChange.CorrectWorkout(id, PlanCorrection.Unmark),
                    texts.getString(R.string.plan_made_back, title),
                )
            PlanDayAction.STOP_MAKING_UP ->
                make(PlanChange.StopMakingUp, texts.getString(R.string.plan_made_as_planned))
        }
    }

    /** Puts right what completes the workout [id]. The sheet that shows it stays open. */
    fun correct(id: String, correction: PlanCorrection) =
        make(PlanChange.CorrectWorkout(id, correction), texts.getString(R.string.plan_made_right))

    /**
     * Makes it at once if it is about one day, else shows it first under the [title]. One with
     * something to say [about] it is always shown. [onDone] once it is made.
     */
    fun propose(
        change: PlanChange,
        title: String,
        message: String,
        onError: (BridgeException) -> Unit = core::fail,
        about: String? = null,
        typical: PlanTypicalChange? = null,
        onDone: () -> Unit = {},
    ) =
        whileWriting(onError) {
            val preview = core.read { it.tryPlanChange(change, LocalDate.now()) }
            coroutineContext.ensureActive()
            if (preview.changedDays > 1u || about != null) {
                proposed = ProposedChange(change, title, message, preview, typical, about, onDone)
                return@whileWriting
            }
            val undo = core.write { it.changePlan(change, message, LocalDate.now()) }
            coroutineContext.ensureActive()
            onDone()
            undo?.let { offer(it, message) }
        }

    /** Makes the change of a [preview] that was shown, which [name] says in a few words. */
    fun save(
        change: PlanChange,
        name: String,
        preview: PlanPreview,
        onError: (BridgeException) -> Unit,
        onDone: () -> Unit,
    ) = make(change, texts.summary(preview, LocalDate.now()), onError, name, onDone)

    /** Offers what was changed last again, also after a restart. */
    fun undoLast(id: String) = whileWriting(core::fail) { undo(id) }

    private fun whileWriting(
        onError: (BridgeException) -> Unit,
        action: suspend CoroutineScope.() -> Unit,
    ) {
        if (isWriting) return
        isWriting = true
        scope.launch {
            try {
                action()
            } catch (e: BridgeException) {
                ensureActive()
                onError(e)
            } finally {
                isWriting = false
            }
        }
    }

    private fun offer(id: String, message: String) {
        scope.launch {
            // One after the other would offer to undo what is no longer the last.
            snackbar.currentSnackbarData?.dismiss()
            val result =
                snackbar.showSnackbar(
                    message,
                    texts.getString(R.string.undo),
                    duration = SnackbarDuration.Long,
                )
            if (result == SnackbarResult.ActionPerformed) undo(id)
        }
    }

    private suspend fun undo(id: String) {
        val isUndone =
            try {
                core.write { it.undoPlanChange(id, LocalDate.now()) }
            } catch (e: BridgeException) {
                coroutineContext.ensureActive()
                core.fail(e)
                return
            }
        coroutineContext.ensureActive()
        snackbar.currentSnackbarData?.dismiss()
        val text = if (isUndone) R.string.plan_undone else R.string.plan_undo_failed
        scope.launch { snackbar.showSnackbar(texts.getString(text)) }
    }
}

@Composable
fun rememberPlanChanges(core: Core, snackbar: SnackbarHostState): PlanChanges {
    val scope = rememberCoroutineScope()
    val texts = LocalResources.current
    return remember(core, snackbar, texts) { PlanChanges(core, scope, snackbar, texts) }
}

/** The weeks it adds to the plan, if it does nothing else to weeks. */
fun PlanPreview.weeksAdded(): List<PlanWeekChange>? = weeks.takeIf {
    it.isNotEmpty() && it.all { week -> week.before == null }
}

/** This week is 4 h now, 4 days changed */
fun Resources.summary(preview: PlanPreview, today: LocalDate): String {
    val days = preview.changedDays.toInt()
    val changed =
        if (preview.pictures.size > 1) {
            val weeks = preview.pictures.size
            val text =
                if (preview.weeksAdded() != null) R.plurals.plan_weeks_are_added
                else R.plurals.plan_weeks_changed
            getQuantityString(text, weeks, weeks)
        } else getQuantityString(R.plurals.plan_days_changed, days, days)
    // Others can be there for what they are compared with.
    val monday = preview.pictures.singleOrNull()?.monday
    val week =
        if (monday == null) preview.weeks.singleOrNull()
        else preview.weeks.find { it.monday == monday }
    if (week == null) return changed
    val before = week.before?.draft?.minutes
    val after = week.after?.draft?.minutes
    if (after == null || before == after) return changed
    val isThisWeek = week.monday == mondayOf(weekPage(today))
    return getString(
        if (isThisWeek) R.string.plan_week_is_now else R.string.plan_that_week_is_now,
        duration(after),
        changed,
    )
}
