package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.checkins.reasons
import de.hugin.app.ui.long
import de.hugin.app.ui.short
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.theme.Palette
import de.hugin.bridge.PlanBar
import de.hugin.bridge.PlanHoldBack
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanStatusAction
import de.hugin.bridge.PlanStatusKind
import de.hugin.bridge.PlanTraining
import de.hugin.bridge.dayAt
import java.time.LocalDate
import kotlin.math.abs

/** What the status row of a week shows. */
class StatusLook(
    @DrawableRes val icon: Int,
    val color: Color,
    val tint: Color,
    val title: String,
    val text: String?,
)

private fun good(title: String, text: String?) =
    StatusLook(R.drawable.ic_check, Palette.signalGreen, Palette.surface, title, text)

fun quiet(@DrawableRes icon: Int, title: String, text: String?) =
    StatusLook(icon, Palette.track, Palette.text, title, text)

/** How the week stands, first of all what needs an answer. */
@Composable
fun PlanTraining.statusLook(today: LocalDate): StatusLook? {
    val status = week.status ?: return null
    val number = week.number ?: PlanNumber.WEEK_MINUTES
    val bar = week.bars?.of(number)
    val all = bar?.let { number.valueText(it.all) }.orEmpty()
    val withPlanned =
        when {
            bar?.lacksSome != true -> stringResource(R.string.plan_with_planned, all)
            bar.all == 0u -> stringResource(R.string.plan_without_times)
            else -> stringResource(R.string.plan_with_planned_least, all)
        }
    return when (val kind = status.kind) {
        is PlanStatusKind.TimeOff ->
            quiet(
                R.drawable.ic_suitcase,
                stringResource(R.string.plan_time_off),
                stringResource(R.string.plan_status_off),
            )
        is PlanStatusKind.Pain ->
            StatusLook(
                R.drawable.ic_heart,
                Palette.signalRed,
                Palette.surface,
                stringResource(R.string.plan_status_pain),
                stringResource(R.string.plan_status_pain_about),
            )
        is PlanStatusKind.Red,
        is PlanStatusKind.Amber ->
            StatusLook(
                R.drawable.ic_heart,
                if (kind is PlanStatusKind.Red) Palette.signalRed else Palette.signalAmber,
                Palette.surface,
                stringResource(
                    if (kind is PlanStatusKind.Red) R.string.plan_tired else R.string.plan_careful
                ),
                reasons(),
            )
        is PlanStatusKind.TooFast ->
            StatusLook(
                R.drawable.ic_arrow_up,
                Palette.signalAmber,
                Palette.surface,
                stringResource(R.string.plan_status_too_fast),
                stringResource(R.string.plan_load_times, kind.ratio),
            )
        is PlanStatusKind.Waiting ->
            quiet(
                R.drawable.ic_sync,
                stringResource(R.string.plan_outcome_waiting),
                readText(today),
            )
        is PlanStatusKind.Good ->
            good(
                stringResource(R.string.plan_status_good),
                week.bars?.minutes?.takeIf { it.lacksDone }?.leastText(kind.off)
                    ?: offText(kind.off),
            )
        is PlanStatusKind.Under ->
            quiet(
                R.drawable.ic_arrow_down,
                stringResource(R.string.plan_status_under),
                offText(kind.off),
            )
        is PlanStatusKind.NothingPlanned ->
            quiet(
                R.drawable.ic_note,
                stringResource(R.string.plan_status_nothing),
                stringResource(
                    if (status.action is PlanStatusAction.FillUsualWeek)
                        R.string.plan_status_nothing_fill
                    else R.string.plan_status_nothing_add
                ),
            )
        is PlanStatusKind.NoGoal ->
            quiet(
                R.drawable.ic_run,
                if (week.isEmpty) stringResource(R.string.plan_status_nothing) else withPlanned,
                stringResource(R.string.plan_status_no_goal),
            )
        is PlanStatusKind.AsPlanned ->
            good(
                stringResource(R.string.plan_status_as_planned),
                withPlanned.takeIf {
                    bar?.done != null && (week.number == PlanNumber.WEEK_DISTANCE || bar.lacksSome)
                },
            )
        is PlanStatusKind.Missed ->
            quiet(
                R.drawable.ic_close,
                stringResource(R.string.plan_status_missed),
                withPlanned.takeIf { week.number != null },
            )
        is PlanStatusKind.Short ->
            quiet(R.drawable.ic_arrow_down, stringResource(R.string.plan_status_short), withPlanned)
        is PlanStatusKind.NothingOnFoot ->
            quiet(
                R.drawable.ic_note,
                stringResource(R.string.plan_status_none_on_foot),
                movedText(),
            )
        is PlanStatusKind.HoursUnknown ->
            quiet(
                R.drawable.ic_note,
                when {
                    bar == null || bar.all == 0u -> stringResource(R.string.plan_without_times)
                    bar.planned == 0u ->
                        stringResource(
                            R.string.plan_done_amount,
                            number.valueText(bar.all, bar.lacksSome),
                        )
                    bar.done == null || bar.done == 0u ->
                        stringResource(
                            R.string.plan_planned_amount,
                            number.valueText(bar.planned, bar.lacksSome),
                        )
                    else -> withPlanned
                },
                movedText()
                    ?: stringResource(
                        when {
                            week.isHeldByRace -> R.string.plan_held_by_race
                            kind.hasSome -> R.string.plan_status_some_unknown
                            else -> R.string.plan_status_unknown
                        }
                    ),
            )
        is PlanStatusKind.EasyWeek ->
            quiet(
                R.drawable.ic_arrow_down,
                stringResource(R.string.plan_easy_week),
                if (number != PlanNumber.WEEK_MINUTES || bar?.planned != kind.goal || bar.lacksSome)
                    withPlanned
                else
                    stringResource(
                        R.string.plan_status_goal,
                        PlanNumber.WEEK_MINUTES.valueText(kind.goal),
                    ),
            )
        is PlanStatusKind.AsGoal ->
            good(
                stringResource(R.string.plan_status_on_track),
                stringResource(R.string.plan_status_as_goal, all),
            )
        is PlanStatusKind.OnTrack ->
            good(
                stringResource(R.string.plan_status_on_track),
                movedText()
                    ?: if (week.isHeldByRace) stringResource(R.string.plan_held_by_race)
                    else withPlanned,
            )
    }
}

/** 12 min under the goal */
@Composable
private fun offText(off: Int): String =
    if (off == 0) stringResource(R.string.plan_off_none)
    else
        stringResource(
            if (off < 0) R.string.plan_off_under else R.string.plan_off_over,
            PlanNumber.WEEK_MINUTES.valueText(abs(off).toUInt()),
        )

/** What is done where some of it has no time: at least 12 min over the goal, or 2 h 50 done. */
@Composable
private fun PlanBar.leastText(off: Int): String =
    when {
        off == 0 -> stringResource(R.string.plan_off_least)
        off > 0 ->
            stringResource(
                R.string.plan_off_over,
                PlanNumber.WEEK_MINUTES.valueText(off.toUInt(), isLeast = true),
            )
        else ->
            stringResource(
                R.string.plan_done_amount,
                PlanNumber.WEEK_MINUTES.valueText(all, isLeast = true),
            )
    }

/** Last read at 07:12, with its day unless it was today. */
@Composable
private fun PlanTraining.readText(today: LocalDate): String? = readAt?.let {
    val time = it.toLocalTime().short()
    stringResource(
        R.string.plan_last_read,
        if (dayAt(it) == today) time else "${it.toLocalDate().shortWithWeekday()}, $time",
    )
}

/** 20 min moved to Sunday, 30 min left out. Null while nothing is made up for. */
@Composable
private fun PlanTraining.movedText(): String? {
    val moved =
        week.moves
            .groupBy { it.to }
            .mapNotNull { (day, moves) ->
                val amounts = moves.mapNotNull { it.amount.text() }
                if (amounts.isEmpty()) null
                else
                    stringResource(
                        R.string.plan_moved_to,
                        amounts.joinToString(),
                        day.dayOfWeek.long(),
                    )
            }
    val left = week.leftOut.text()?.let { stringResource(R.string.plan_left_out, it) }
    return (moved + listOfNotNull(left)).takeIf { it.isNotEmpty() }?.joinToString()
}

@Composable
fun PlanHoldBack.text(): String =
    stringResource(
        when (this) {
            PlanHoldBack.SIGNAL -> R.string.plan_held_signal
            PlanHoldBack.PAIN -> R.string.plan_held_pain
            PlanHoldBack.LOAD -> R.string.plan_held_load
        }
    )
