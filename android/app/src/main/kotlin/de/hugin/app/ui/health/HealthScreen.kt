package de.hugin.app.ui.health

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Claude
import de.hugin.app.ClaudeKey
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.checkins.icon
import de.hugin.app.ui.checkins.question
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.CardsBelow
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.LinkRow
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.QuietButton
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.duration
import de.hugin.app.ui.plan.BigNumber
import de.hugin.app.ui.plan.Chevron
import de.hugin.app.ui.plan.DOT
import de.hugin.app.ui.plan.DayOfPlan
import de.hugin.app.ui.plan.EffortBar
import de.hugin.app.ui.plan.EffortKeys
import de.hugin.app.ui.plan.IconRow
import de.hugin.app.ui.plan.ReviewRow
import de.hugin.app.ui.plan.TrainingCard
import de.hugin.app.ui.plan.inside
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.plan.namedSignal
import de.hugin.app.ui.plan.planDay
import de.hugin.app.ui.plan.rememberPlanChanges
import de.hugin.app.ui.plan.sizes
import de.hugin.app.ui.plan.word
import de.hugin.app.ui.settings.GarminHintCard
import de.hugin.app.ui.settings.garminConnectOpener
import de.hugin.app.ui.settings.garminKeyHint
import de.hugin.app.ui.settings.syncLine
import de.hugin.app.ui.short
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.CheckInPart
import de.hugin.bridge.GarminKeyHint
import de.hugin.bridge.HealthBodyBattery
import de.hugin.bridge.HealthDone
import de.hugin.bridge.HealthGap
import de.hugin.bridge.HealthInPlan
import de.hugin.bridge.HealthMain
import de.hugin.bridge.HealthMeasure
import de.hugin.bridge.HealthMoment
import de.hugin.bridge.HealthNormal
import de.hugin.bridge.HealthRow
import de.hugin.bridge.HealthValues
import de.hugin.bridge.PlanGrowth
import de.hugin.bridge.SignalMeasure
import de.hugin.bridge.SyncTrigger
import de.hugin.bridge.dayAt
import java.time.LocalDate
import java.time.LocalDateTime

/** Where the main screen of Health leads. */
class HealthLinks(
    val onOpenGarmin: () -> Unit,
    val onOpenTraining: (setsUp: Boolean) -> Unit,
    val onReviewWeek: () -> Unit,
    val onOpenCheckIn: () -> Unit,
    val onOpenValue: (HealthMeasure) -> Unit,
    val onOpenNight: (LocalDate) -> Unit,
    val onOpenActivity: (Long) -> Unit,
    val onOpenWeek: () -> Unit,
    val onOpenActivities: () -> Unit,
    val onOpenPastCheckIns: () -> Unit,
)

/** This morning against your normal, below the training of today. */
@Composable
fun HealthScreen(
    core: Core,
    garmin: Garmin,
    claude: Claude,
    now: LocalDateTime,
    /** Null until it is known whether there is a key. */
    moment: HealthMoment?,
    bottomBar: @Composable () -> Unit,
    links: HealthLinks,
) {
    val today = dayAt(now)
    val loaded =
        core.query(moment) { hugin -> moment?.let { it.today to hugin.healthNormal(it) } }?.value
    val plan = core.query(now) { it.planDay(dayAt(now), now) }
    val snackbar = remember { SnackbarHostState() }
    val changes = rememberPlanChanges(core, snackbar)
    val hasNewAnswer = core.query { it.hasNewCoachAnswer() }?.value == true
    val status = core.query(now) { it.garminStatus(now) }?.value
    val garminState by garmin.state.collectAsStateWithLifecycle()
    val claudeState by claude.state.collectAsStateWithLifecycle()
    val isReviewDue = core.query(now) { it.isCoachReviewDue(now) }?.value
    val hint = core.garminKeyHint(garminState?.expiresOn, now)
    Scaffold(bottomBar = bottomBar, snackbarHost = { SnackbarHost(snackbar) }) { padding ->
        // Composed with its cards only: an empty column would forget how far it was scrolled.
        val state = garminState
        if (plan == null) return@Scaffold
        if (loaded == null || status == null || state == null || hint == null) return@Scaffold
        // It needs a key, so it does not nag without one.
        val asksForReview =
            isReviewDue?.and((claudeState ?: return@Scaffold).key == ClaudeKey.STORED)
                ?: return@Scaffold
        val hasKey = state.expiresOn != null
        val (day, normal) = loaded
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                // The button to dismiss it goes, and the line leads elsewhere.
                .ignoringTapsAfter(asksForReview, SETTLE_MILLIS)
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            val line = syncLine(state, status, today, hint.value == GarminKeyHint.Rejected)
            val until = normal.watchUntil.takeIf { hasKey && !line.isError && !state.isSyncing }
            MainHeader(
                stringResource(R.string.health),
                until?.let { stringResource(R.string.health_watch_until, it.inside(now)) }
                    ?: if (hasKey || line.isError) line.text
                    else stringResource(R.string.health_not_connected),
                line.isError,
            ) {
                if (hasKey) {
                    RoundButton(
                        R.drawable.ic_sync,
                        stringResource(R.string.garmin_sync),
                        { garmin.sync(SyncTrigger.BUTTON) },
                        enabled = !state.isSyncing,
                    )
                }
            }
            hint.value?.let { GarminHintCard(it, onOpen = links.onOpenGarmin) }
            // Another day is just there: nothing moves from one to the other.
            key(day) {
                val isLate = normal.main?.missing == HealthGap.NOT_HERE_YET
                val asksToCheckIn = normal.isCheckInOpen && !isLate
                CardsBelow(listOf(asksForReview, isLate, asksToCheckIn)) {
                    Column {
                        TrainingCard(
                            plan.value,
                            day,
                            changes,
                            hasNewAnswer,
                            onOpen = { links.onOpenTraining(false) },
                            onSetUp = { links.onOpenTraining(true) },
                        )
                        Appearing(asksForReview, above = Space.gap) {
                            ReviewRow(
                                links.onReviewWeek,
                                onDismiss = { core.send { it.dismissCoachReview(now) } },
                            )
                        }
                        Appearing(isLate, above = Space.gap) { LateCard(garmin, state.isSyncing) }
                        Appearing(asksToCheckIn, above = Space.gap) {
                            CheckInRow(normal.signalFollows, links.onOpenCheckIn)
                        }
                    }
                    if (!hasKey) ConnectCard(normal.hasData, links.onOpenGarmin)
                    normal.done.forEach { done ->
                        DoneCard(done, isOnly = normal.done.size == 1) {
                            links.onOpenActivity(done.activity.id)
                        }
                    }
                    normal.bodyBattery?.let { BodyBatteryCard(it, now) }
                    normal.main?.let { main ->
                        ValuesCard(main, plan.value.named(), day) { measure, of ->
                            when (measure) {
                                HealthMeasure.SLEEP -> links.onOpenNight(of)
                                HealthMeasure.LOAD -> links.onOpenWeek()
                                else -> links.onOpenValue(measure)
                            }
                        }
                        NeedsCard(main, links)
                    }
                    LinksCard(normal, hasKey, day, links)
                }
            }
        }
    }
}

/** What the training card says of the morning, so that it stands there only once. */
private fun DayOfPlan?.named(): Set<HealthMeasure> {
    val signal = this?.training?.namedSignal ?: return emptySet()
    return signal.readings
        .filter { it.flagged }
        .map {
            when (it.measure) {
                SignalMeasure.SLEEP_MINUTES -> HealthMeasure.SLEEP
                SignalMeasure.SLEEP_SCORE -> HealthMeasure.SLEEP_SCORE
                SignalMeasure.HRV -> HealthMeasure.HRV
                SignalMeasure.RESTING_HEART_RATE -> HealthMeasure.RESTING_HEART_RATE
                SignalMeasure.BODY_BATTERY -> HealthMeasure.BODY_BATTERY
            }
        }
        .toSet()
}

/** 07:12, or yesterday, 22:40, or Thu, 24 Dec, 01:00 */
@Composable
private fun LocalDateTime.inside(now: LocalDateTime): String {
    val time = toLocalTime().short()
    val today = dayAt(now)
    val dayOfApp = dayAt(this)
    if (dayOfApp == today) return time
    val day = toLocalDate()
    // Seen before 4:00, "today, 01:00" would be a day ago.
    val isMisleading = now.toLocalDate() != today && dayOfApp != day
    val name =
        when {
            isMisleading -> day.shortWithWeekday()
            day in today.minusDays(1)..today -> day.named(today).inside()
            else -> day.named(today)
        }
    return listOf(name, time).joinToString()
}

/** Last night is not here yet, and what brings it. */
@Composable
private fun LateCard(garmin: Garmin, isSyncing: Boolean) {
    val onOpen = garminConnectOpener(garmin)
    HuginCard {
        IconRow(R.drawable.ic_sync, onClick = null) {
            Text(
                stringResource(R.string.night_missing),
                style = MaterialTheme.typography.titleMedium,
            )
            Caption(stringResource(R.string.health_watch_old_about))
        }
        val sync =
            @Composable { modifier: Modifier ->
                QuietButton(
                    stringResource(
                        if (isSyncing) R.string.garmin_syncing else R.string.garmin_sync
                    ),
                    { garmin.sync(SyncTrigger.BUTTON) },
                    modifier,
                    isMain = onOpen == null,
                    enabled = !isSyncing,
                )
            }
        val open =
            @Composable { modifier: Modifier ->
                if (onOpen != null) {
                    QuietButton(
                        stringResource(R.string.garmin_connect_open),
                        onOpen,
                        modifier,
                        isMain = true,
                    )
                }
            }
        if (isLargeFont()) {
            open(Modifier.fillMaxWidth())
            sync(Modifier.fillMaxWidth())
        } else {
            Row(
                Modifier.height(IntrinsicSize.Min),
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                sync(Modifier.weight(1f).fillMaxHeight())
                if (onOpen != null) open(Modifier.weight(OPEN_SHARE).fillMaxHeight())
            }
        }
    }
}

/** Its words are longer than those beside it. */
private const val OPEN_SHARE = 1.4f

@Composable
private fun CheckInRow(signalFollows: Boolean, onClick: () -> Unit) {
    HuginCard(
        onClick = onClick,
        contentPadding = PaddingValues(horizontal = Space.card, vertical = Space.tight),
    ) {
        IconRow(
            CheckInPart.MORNING.icon,
            onClick = null,
            tint = Palette.accent,
            end = { Chevron() },
        ) {
            Text(
                stringResource(CheckInPart.MORNING.question),
                style = MaterialTheme.typography.titleMedium,
            )
            if (signalFollows) Caption(stringResource(R.string.health_check_in_first))
        }
    }
}

/** Says without a key what the screen is for, or with [hasData] that no more arrives. */
@Composable
private fun ConnectCard(hasData: Boolean, onOpenGarmin: () -> Unit) {
    HuginCard {
        IconRow(R.drawable.ic_heart, onClick = null, tint = Palette.accent) {
            Text(
                stringResource(
                    if (hasData) R.string.health_not_connected else R.string.health_connect
                ),
                style = MaterialTheme.typography.titleMedium,
            )
            About(
                stringResource(
                    if (hasData) R.string.health_not_connected_about
                    else R.string.health_connect_about
                )
            )
        }
        MainButton(
            stringResource(R.string.key_enter),
            onOpenGarmin,
            Modifier.padding(top = Space.gap),
        )
    }
}

/**
 * A workout of today with what the training card does not say: how hard it was, or all of it if it
 * was not planned or not the [isOnly] one.
 */
@Composable
private fun DoneCard(done: HealthDone, isOnly: Boolean, onClick: () -> Unit) {
    val activity = done.activity
    val zones = done.zones
    val effort = zones?.text(done.plan)
    val isPlanned = done.plan is HealthInPlan.Planned
    HuginCard(onClick = onClick) {
        IconRow(activity.sport.icon(), onClick = null, end = { Chevron() }) {
            val title = done.plan.title(activity)
            Text(
                when {
                    isPlanned && isOnly && effort != null -> effort
                    done.plan is HealthInPlan.Extra ->
                        stringResource(R.string.plan_not_planned, title)
                    else -> title
                },
                style = MaterialTheme.typography.titleMedium,
            )
            if (!isPlanned || !isOnly) {
                activity
                    .sizes()
                    .takeIf { it.isNotEmpty() }
                    ?.let {
                        Text(it.joinToString(DOT), style = MaterialTheme.typography.labelLarge)
                    }
            }
            if ((done.plan as? HealthInPlan.Extra)?.counts == true)
                Caption(stringResource(R.string.health_counts))
            else done.beats()?.let { Caption(it) }
        }
        zones?.let {
            EffortBar(it)
            EffortKeys(it)
        }
    }
}

/** What is left of it now. */
@Composable
private fun BodyBatteryCard(battery: HealthBodyBattery, now: LocalDateTime) {
    val value = battery.value.toInt()
    val at = battery.at?.let { stringResource(R.string.health_at, it.inside(now)) }
    HuginCard {
        Row(
            Modifier.semantics(mergeDescendants = true) {},
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                stringResource(R.string.health_battery),
                style = MaterialTheme.typography.bodyLarge,
            )
            if (isLargeFont()) Spacer(Modifier.weight(1f))
            else ProgressBar(value / 100.0, Modifier.weight(1f), Palette.outline)
            Text(
                stringResource(R.string.signal_number, value),
                Modifier.alignByBaseline(),
                style = MaterialTheme.typography.titleLarge,
            )
            at?.takeUnless { isLargeFont() }?.let { Caption(it, Modifier.alignByBaseline()) }
        }
        if (isLargeFont()) {
            ProgressBar(value / 100.0, color = Palette.outline)
            at?.let { Caption(it) }
        }
    }
}

/** What is slept too little and how fast training grows. */
@Composable
private fun NeedsCard(main: HealthMain, links: HealthLinks) {
    val needed = main.sleepNeeded
    val load = main.load
    if (needed == null && load == null) return
    HuginCard {
        needed?.let { SleepNeededRow(it) { links.onOpenValue(HealthMeasure.SLEEP) } }
        if (needed != null && load != null) HorizontalDivider(color = Palette.track)
        load?.let { LoadRow(it, main.growth, links.onOpenWeek) }
    }
}

@Composable
private fun LoadRow(row: HealthRow, growth: PlanGrowth?, onClick: () -> Unit) {
    val measure = HealthMeasure.LOAD
    val value = measure.text(row.judged.value ?: return)
    val usual = stringResource(R.string.health_times_usual)
    val word = growth?.let { stringResource(it.word) }
    val days = stringResource(R.string.health_last_days)
    val name = stringResource(measure.label)
    TextAndChart(
        listOfNotNull(name, "$value $usual", word, days).joinToString(),
        onClick,
        text = {
            CardLabel(measure.icon, name)
            BigNumber(value, usual)
            word?.let { Text(it, style = MaterialTheme.typography.labelLarge) }
            Caption(days)
        },
    ) {
        RowChart(row)
    }
}

@get:StringRes
private val PlanGrowth.word: Int
    get() =
        when (this) {
            PlanGrowth.STEADY -> R.string.health_steady
            PlanGrowth.RISING -> R.string.health_rising
            PlanGrowth.TOO_FAST -> R.string.health_too_fast
        }

@Composable
private fun LinksCard(
    normal: HealthNormal,
    hasKey: Boolean,
    today: LocalDate,
    links: HealthLinks,
) {
    val isLearning = normal.main?.values is HealthValues.Learning
    HuginCard(contentPadding = PaddingValues(horizontal = Space.card, vertical = Space.gap)) {
        if (hasKey && isLearning) {
            LinkRow(
                R.drawable.ic_sync,
                stringResource(R.string.health_import),
                onClick = links.onOpenGarmin,
            )
        }
        if (hasKey || normal.hasData) {
            LinkRow(
                R.drawable.ic_calendar,
                stringResource(R.string.health_week),
                stringResource(R.string.plan_this_week).takeUnless { isLearning },
                links.onOpenWeek,
            )
            val latest = normal.activities
            LinkRow(
                R.drawable.ic_run,
                stringResource(R.string.activities),
                latest?.let {
                    if (isLearning) stringResource(R.string.health_so_far, it.count.toString())
                    else
                        listOfNotNull(
                                it.day.named(today),
                                it.minutes?.let { time -> duration(time) },
                            )
                            .joinToString()
                },
                links.onOpenActivities,
            )
        }
        LinkRow(
            R.drawable.ic_note,
            stringResource(R.string.check_in_past),
            onClick = links.onOpenPastCheckIns,
        )
    }
}
