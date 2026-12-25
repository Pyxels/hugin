package de.hugin.app.ui.settings

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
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
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Claude
import de.hugin.app.Core
import de.hugin.app.Garmin
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.targets.goalText
import de.hugin.app.ui.targets.rateText
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Motion
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.TargetsScreen
import de.hugin.bridge.dayAt
import java.time.LocalDateTime

/** One row per group, each opening a [GroupScreen]. */
@Composable
fun SettingsScreen(
    core: Core,
    garmin: Garmin,
    claude: Claude,
    now: LocalDateTime,
    onBack: () -> Unit,
    onOpenGarmin: () -> Unit,
    onOpenClaude: () -> Unit,
    onOpenFoodAndWeight: () -> Unit,
    onOpenData: () -> Unit,
    onOpenFoodData: () -> Unit,
    onOpenCheckIns: () -> Unit,
    isFeedbackOn: Boolean,
    onOpenFeedback: () -> Unit,
) {
    val today = dayAt(now)
    val backup = core.query(today) { it.backupStatus(today) }?.value
    val access by garmin.state.collectAsStateWithLifecycle()
    val garminLine = access?.let { garminLine(core, it, now) }
    val claudeState by claude.state.collectAsStateWithLifecycle()
    val costs = core.query(today) { it.claudeCosts(today) }?.value
    val claudeLine = claudeState?.let { state -> costs?.let { claudeLine(state, it) } }
    val targets = core.query(today) { it.targetsScreen(today) }?.value
    val reminders = core.query { it.reminderSettings() }?.value
    GroupScreen(
        stringResource(R.string.settings),
        onBack,
        isLoaded = listOf(backup, garminLine, claudeLine, targets, reminders).all { it != null },
    ) {
        garminLine?.let {
            GroupRow(stringResource(R.string.garmin), it.text, onOpenGarmin, isError = it.isError)
        }
        claudeLine?.let {
            GroupRow(stringResource(R.string.claude), it.text, onOpenClaude, isError = it.isError)
        }
        targets?.let {
            GroupRow(stringResource(R.string.food_and_weight), targetLine(it), onOpenFoodAndWeight)
        }
        val isReminding = reminders?.run { isMorningOn || isEveningOn } == true
        GroupRow(
            stringResource(R.string.check_ins),
            stringResource(if (isReminding) R.string.reminders_on else R.string.reminders_off),
            onOpenCheckIns,
        )
        GroupRow(stringResource(R.string.your_data), lastExportText(backup?.exported), onOpenData)
        GroupRow(
            stringResource(R.string.food_data),
            stringResource(R.string.food_data_from),
            onOpenFoodData,
        )
        GroupRow(
            stringResource(R.string.feedback),
            stringResource(if (isFeedbackOn) R.string.feedback_on else R.string.feedback_off),
            onOpenFeedback,
        )
    }
}

/** 2,150 kcal \u00b7 Lose 0.4 kg a week, or what the target leads to instead */
@Composable
private fun targetLine(targets: TargetsScreen): String =
    when (targets) {
        is TargetsScreen.Setup -> stringResource(R.string.settings_no_target)
        is TargetsScreen.Targets ->
            stringResource(
                R.string.settings_target,
                targets.outlook.kcal.toDouble(),
                if (targets.outlook.isOffGoal) rateText(targets.outlook.weeklyKg)
                else goalText(targets.choice.goal, targets.outlook.goalKg),
            )
    }

/** What a [GroupRow] says about its group, or a header about the sync. */
class GroupLine(val text: String, val isError: Boolean)

/** Leads to a group, or unfolds it below, for which [isOpen] is not null. */
@Composable
fun GroupRow(
    title: String,
    line: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    isError: Boolean = false,
    isOpen: Boolean? = null,
) {
    val turn =
        animateFloatAsState(if (isOpen == true) 180f else 0f, Motion.change(), label = "arrow")
    HuginCard(modifier, onClick) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(
                Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(Space.tight),
            ) {
                Text(title, style = MaterialTheme.typography.titleMedium)
                Text(
                    line,
                    color = if (isError) Palette.error else Palette.muted,
                    style = MaterialTheme.typography.titleSmall,
                )
            }
            Icon(
                painterResource(
                    if (isOpen == null) R.drawable.ic_chevron_right else R.drawable.ic_chevron_down
                ),
                contentDescription = null,
                Modifier.size(IconSize.large).graphicsLayer { rotationZ = turn.value },
                tint = Palette.muted,
            )
        }
    }
}

/** The settings of one group, or the list of them. For [about] and [action] see [SubHeader]. */
@Composable
fun GroupScreen(
    title: String,
    onBack: () -> Unit,
    isLoaded: Boolean = true,
    scroll: ScrollState = rememberScrollState(),
    about: String? = null,
    mark: @Composable () -> Unit = {},
    action: @Composable RowScope.() -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    Scaffold { padding ->
        // Composed with its cards only: an empty column would forget how far it was scrolled.
        if (!isLoaded) return@Scaffold
        Column(
            Modifier.fillMaxSize().padding(padding).verticalScroll(scroll).padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(title, onBack, about, mark = mark, action = action)
            content()
        }
    }
}
