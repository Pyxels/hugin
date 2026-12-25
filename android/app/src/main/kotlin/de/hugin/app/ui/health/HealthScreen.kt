package de.hugin.app.ui.health

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Claude
import de.hugin.app.ClaudeKey
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.CardsBelow
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.plan.ReviewRow
import de.hugin.app.ui.plan.TrainingCard
import de.hugin.app.ui.plan.planDay
import de.hugin.app.ui.plan.rememberPlanChanges
import de.hugin.app.ui.settings.GarminConnectButton
import de.hugin.app.ui.settings.GarminHintCard
import de.hugin.app.ui.settings.garminConnectOpener
import de.hugin.app.ui.settings.garminKeyHint
import de.hugin.app.ui.settings.syncLine
import de.hugin.app.ui.short
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.GarminKeyHint
import de.hugin.bridge.SyncTrigger
import de.hugin.bridge.WatchData
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId

/** Last night, the daily numbers, the training plan and the latest activities. */
@Composable
fun HealthScreen(
    core: Core,
    garmin: Garmin,
    claude: Claude,
    now: LocalDateTime,
    bottomBar: @Composable () -> Unit,
    onOpenGarmin: () -> Unit,
    onOpenActivities: () -> Unit,
    onOpenTraining: (setsUp: Boolean) -> Unit,
    onReviewWeek: () -> Unit,
) {
    val today = now.toLocalDate()
    val loaded = core.query(today) { today to it.healthScreen(today) }?.value
    val plan = core.query(now) { it.planDay(now.toLocalDate(), now) }
    val snackbar = remember { SnackbarHostState() }
    val changes = rememberPlanChanges(core, snackbar)
    val hasNewAnswer = core.query { it.hasNewCoachAnswer() }?.value == true
    val status = core.query(today) { it.garminStatus(today) }?.value
    val dailySyncedAt = status?.dailySyncedAt
    val watchData = core.query(dailySyncedAt) { it.oldWatchData(utcOffset(dailySyncedAt)) }
    val garminState by garmin.state.collectAsStateWithLifecycle()
    val claudeState by claude.state.collectAsStateWithLifecycle()
    val isReviewDue = core.query(now) { it.isCoachReviewDue(now) }?.value
    val hint = core.garminKeyHint(garminState?.expiresOn, today)
    Scaffold(bottomBar = bottomBar, snackbarHost = { SnackbarHost(snackbar) }) { padding ->
        // Composed with its cards only: an empty column would forget how far it was scrolled.
        val state = garminState
        if (plan == null) return@Scaffold
        if (loaded == null || status == null || state == null || hint == null || watchData == null)
            return@Scaffold
        // It needs a key, so it does not nag without one.
        val asksForReview =
            isReviewDue?.and((claudeState ?: return@Scaffold).key == ClaudeKey.STORED)
                ?: return@Scaffold
        val hasKey = state.expiresOn != null
        val (day, screen) = loaded
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                // The button to dismiss it goes, and the line leads elsewhere.
                .ignoringTapsAfter(asksForReview, SETTLE_MILLIS)
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            val isRejected = hint.value == GarminKeyHint.Rejected
            val line = syncLine(state, status, today, isRejected)
            MainHeader(stringResource(R.string.health), line.text, line.isError) {
                if (hasKey) {
                    RoundButton(
                        R.drawable.ic_sync,
                        stringResource(R.string.garmin_sync),
                        { garmin.sync(SyncTrigger.BUTTON) },
                        enabled = !state.isSyncing,
                    )
                }
            }
            hint.value?.let { GarminHintCard(it, onOpen = onOpenGarmin) }
            if (!hasKey) ConnectCard(screen.cards.hasData, onOpenGarmin)
            // Another day is just there: nothing moves from one to the other.
            key(day) {
                val isShown = hasKey || screen.cards.hasData
                val oldData = watchData.value.takeIf { hasKey }
                CardsBelow(listOf(asksForReview, oldData)) {
                    Column {
                        TrainingCard(
                            plan.value,
                            day,
                            changes,
                            hasNewAnswer,
                            onOpen = { onOpenTraining(false) },
                            onSetUp = { onOpenTraining(true) },
                        )
                        Appearing(asksForReview, above = Space.gap) {
                            ReviewRow(
                                onReviewWeek,
                                onDismiss = { core.send { it.dismissCoachReview(now) } },
                            )
                        }
                    }
                    if (isShown) {
                        Column {
                            Appearing(oldData, below = Space.gap) {
                                OldWatchDataCard(it, garmin, today)
                            }
                            SleepCard(screen.cards, screen.week, today)
                        }
                        AllNumbersCard(screen.cards.numbers, screen.moreNumbers, today)
                    }
                    if (isShown) {
                        ActivitiesCard(
                            screen.activities,
                            today,
                            none = noneText(screen.hasFetchedActivities, R.string.activities_none),
                            onOpenActivities,
                        )
                    }
                }
            }
        }
    }
}

/** Of the phone at that instant, in seconds. */
private fun utcOffset(millis: Long?): Int {
    val at = millis?.let(Instant::ofEpochMilli) ?: Instant.now()
    return ZoneId.systemDefault().rules.getOffset(at).totalSeconds
}

/** Says until when there is data of the watch, and offers to open Garmin Connect for more. */
@Composable
private fun OldWatchDataCard(until: WatchData, garmin: Garmin, today: LocalDate) {
    val onOpen = garminConnectOpener(garmin)
    HuginCard(
        contentPadding =
            PaddingValues(
                start = Space.card,
                top = Space.card,
                end = Space.card,
                bottom = if (onOpen == null) Space.card else Space.tight,
            )
    ) {
        val time = until.time.short()
        Text(
            stringResource(
                R.string.health_watch_old,
                if (until.day == today) time else "${until.day.shortWithWeekday()}, $time",
            ),
            style = MaterialTheme.typography.titleMedium,
        )
        About(stringResource(R.string.health_watch_old_about))
        onOpen?.let { GarminConnectButton(it) }
    }
}

/** Says without a key what the screen is for, or with [hasData] that no more arrives. */
@Composable
private fun ConnectCard(hasData: Boolean, onOpenGarmin: () -> Unit) {
    HuginCard {
        Text(
            stringResource(if (hasData) R.string.health_not_connected else R.string.health_connect),
            style = MaterialTheme.typography.titleMedium,
        )
        Text(
            stringResource(
                if (hasData) R.string.health_not_connected_about else R.string.health_connect_about
            ),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
        Button(
            onOpenGarmin,
            Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(stringResource(R.string.key_enter))
        }
    }
}
