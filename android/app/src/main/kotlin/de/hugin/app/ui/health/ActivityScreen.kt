package de.hugin.app.ui.health

import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardTitle
import de.hugin.app.ui.components.ChartAxis
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.columnX
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.DoneText
import de.hugin.app.ui.plan.EffortBar
import de.hugin.app.ui.plan.EffortKeys
import de.hugin.app.ui.plan.Measure
import de.hugin.app.ui.plan.label
import de.hugin.app.ui.plan.listed
import de.hugin.app.ui.plan.valueText
import de.hugin.app.ui.settings.GroupScreen
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.app.ui.titleIn
import de.hugin.bridge.HealthActivityPage
import de.hugin.bridge.HealthDone
import de.hugin.bridge.HealthEffort
import de.hugin.bridge.HealthInPlan
import de.hugin.bridge.HealthLoads
import de.hugin.bridge.HealthMoment
import de.hugin.bridge.HealthMorningAfter
import de.hugin.bridge.PlanEasyShare
import de.hugin.bridge.PlanNumber
import java.time.DayOfWeek
import java.time.LocalDate
import kotlin.math.roundToInt

/** What an activity was, against the plan and the last weeks, and the morning after it. */
@Composable
fun ActivityScreen(
    core: Core,
    id: Long,
    moment: HealthMoment,
    onBack: () -> Unit,
    onOpenWorkout: (id: String, day: LocalDate) -> Unit,
) {
    val loaded = core.query(id, moment) { it.healthActivity(id, moment) } ?: return
    val page = loaded.value
    if (page == null) {
        GroupScreen(stringResource(R.string.activity), onBack) {
            HuginCard { NoneText(stringResource(R.string.activity_gone)) }
        }
        return
    }
    val done = page.done
    val activity = done.activity
    val about =
        listOfNotNull(
            activity.day.titleIn(moment.today),
            done.started?.short(),
            done.kcal?.let { stringResource(R.string.food_kcal, it.toDouble()) },
        )
    GroupScreen(
        done.plan.title(activity),
        onBack,
        about = about.joinToString(),
        mark = { EffortMark(done.plan) },
    ) {
        PlanCard(page, onOpenWorkout)
        done.zones?.let { ZonesCard(it, done) }
        page.loads?.let { LoadsCard(it, done.load) }
        page.after?.let { AfterCard(it, moment.today) }
    }
}

/** Its sizes beside the planned ones, and the way to the workout it completed. */
@Composable
private fun PlanCard(
    page: HealthActivityPage,
    onOpenWorkout: (id: String, day: LocalDate) -> Unit,
) {
    val activity = page.done.activity
    val plan = page.done.plan
    val workout = (plan as? HealthInPlan.Planned)?.workout
    HuginCard(onClick = workout?.let { { onOpenWorkout(it.id, it.day) } }) {
        val text = plan.text()
        if (workout != null) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                DoneText(text.orEmpty(), Modifier.weight(1f))
                Chevron()
            }
        } else if (text != null) {
            Text(text, style = MaterialTheme.typography.titleMedium)
        }
        page.measures.forEach { Measure(it) }
        if (page.measures.isNotEmpty()) {
            Caption(stringResource(R.string.plan_line_is_plan))
            return@HuginCard
        }
        listOf(
                PlanNumber.WORKOUT_MINUTES to activity.minutes,
                PlanNumber.WORKOUT_DISTANCE to activity.distance,
                PlanNumber.WORKOUT_CLIMB to activity.climb,
            )
            .forEach { (number, value) ->
                if (value != null) {
                    StartAndEnd(
                        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
                        end = {
                            Text(
                                number.valueText(value),
                                style = MaterialTheme.typography.titleMedium,
                            )
                        },
                    ) {
                        Label(stringResource(number.label))
                    }
                }
            }
    }
}

@Composable
private fun ZonesCard(zones: PlanEasyShare, done: HealthDone) {
    HuginCard {
        CardTitle(zones.text(done.plan), done.beats())
        EffortBar(zones)
        EffortKeys(zones)
    }
}

/** Average 158 bpm, highest 181 */
@Composable
fun HealthDone.beats(): String? {
    val average = averageHeartRate?.toInt() ?: return null
    val highest = highestHeartRate ?: return stringResource(R.string.activity_average, average)
    return stringResource(R.string.activity_beats, average, highest.toString())
}

/** The load of each day of the last weeks, with the activity at the end. */
@Composable
private fun LoadsCard(loads: HealthLoads, load: Double?) {
    val value = stringResource(R.string.signal_number, (load ?: return).roundToInt())
    val about =
        loads.more?.let { more ->
            if (more.isEmpty()) stringResource(R.string.activity_most)
            else
                stringResource(R.string.activity_more, listed(more.map { stringResource(it.days) }))
        }
    HuginCard {
        CardTitle(stringResource(R.string.health_load_of, value), about)
        val days = loads.days
        val style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.ExtraBold)
        val number = rememberTextMeasurer().measure(value, style)
        Canvas(Modifier.fillMaxWidth().padding(top = Space.tight).height(ChartMark.loads)) {
            val top = number.size.height + ChartMark.segmentGap.toPx()
            val room = size.height - top
            val width = minOf(size.width / days.size * BAR_SHARE, ChartMark.nightWidth.toPx())
            days.forEachIndexed { index, day ->
                val x = columnX(size.width, index, days.size, 0.dp)
                val isLast = index == days.lastIndex
                val hasLoad = day.load != null
                val height =
                    if (hasLoad) maxOf(room * day.share.toFloat(), WeekMark.rest.toPx())
                    else ChartMark.segmentGap.toPx()
                val color =
                    when {
                        !hasLoad -> Palette.otherSport
                        isLast -> Palette.accent
                        else -> Palette.accentSoft
                    }
                drawRoundRect(
                    color,
                    Offset(x - width / 2, size.height - height),
                    Size(width, height),
                    CornerRadius(minOf(Radius.barEnd.toPx(), height / 2)),
                )
                if (isLast) {
                    val left = minOf(x - number.size.width / 2f, size.width - number.size.width)
                    drawText(number, Palette.text, Offset(left, size.height - height - top))
                }
            }
        }
        val mondays = days.mapIndexedNotNull { index, day ->
            (index to day.day.dayAndMonth()).takeIf { day.day.dayOfWeek == DayOfWeek.MONDAY }
        }
        ChartAxis(days.size, mondays, strongAt = null)
    }
}

private const val BAR_SHARE = 0.7f

/** hard days, for "more only on" them. */
@get:StringRes
private val HealthEffort.days: Int
    get() =
        when (this) {
            HealthEffort.REST -> R.string.activity_rest_days
            HealthEffort.EASY -> R.string.activity_easy_days
            HealthEffort.HARD -> R.string.activity_hard_days
            HealthEffort.LONG -> R.string.activity_long_days
        }

@Composable
private fun AfterCard(after: HealthMorningAfter, today: LocalDate) {
    HuginCard {
        CardTitle(stringResource(R.string.health_morning_after), after.day.named(today))
        if (after.gap != null) NoneText(stringResource(R.string.health_not_worn))
        else listOf(after.hrv, after.heartRate).forEach { MeasureRow(it) }
    }
}
