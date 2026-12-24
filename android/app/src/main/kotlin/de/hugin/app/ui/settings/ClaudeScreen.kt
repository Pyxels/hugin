package de.hugin.app.ui.settings

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Claude
import de.hugin.app.ClaudeState
import de.hugin.app.Core
import de.hugin.app.NewKey
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.PillFlow
import de.hugin.app.ui.costText
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.ClaudeCosts
import de.hugin.bridge.ClaudeModel
import java.time.LocalDate

/** The key of the Claude API, the models, the page about the user and what Claude cost. */
@Composable
fun ClaudeScreen(
    core: Core,
    claude: Claude,
    today: LocalDate,
    onBack: () -> Unit,
    onOpenAbout: () -> Unit,
) {
    val costs = core.query(today) { it.claudeCosts(today) }?.value
    val models = core.query { Models(it.claudeModel(), it.coachModel()) }?.value
    val state by claude.state.collectAsStateWithLifecycle()
    GroupScreen(
        stringResource(R.string.claude),
        onBack,
        isLoaded = costs != null && models != null && state != null,
    ) {
        Cards(
            core,
            claude,
            state ?: return@GroupScreen,
            models ?: return@GroupScreen,
            costs ?: return@GroupScreen,
            onOpenAbout,
        )
    }
}

/** Who reads labels and meals, and who is the coach. */
private class Models(val reading: ClaudeModel, val coach: ClaudeModel)

/** The model, or what is wrong with the key, for the list of the settings. */
@Composable
fun claudeLine(state: ClaudeState, model: ClaudeModel): GroupLine =
    when {
        state.isKeyUnreadable ->
            GroupLine(stringResource(R.string.key_line_unreadable), isError = true)
        state.hasKey -> GroupLine(stringResource(model.label), isError = false)
        else -> GroupLine(stringResource(R.string.claude_no_key), isError = false)
    }

@Composable
private fun Cards(
    core: Core,
    claude: Claude,
    state: ClaudeState,
    models: Models,
    costs: ClaudeCosts,
    onOpenAbout: () -> Unit,
) {
    // Not saved: the typed key is not either.
    var entering by remember { mutableStateOf(false) }
    val onEnter = {
        claude.clearNewKey()
        entering = true
    }
    KeyCard(state, onEnter, onRemove = claude::removeKey)
    if (state.hasKey) {
        ModelCard(R.string.claude_model, models.reading, { it.about }) { model ->
            core.send { it.setClaudeModel(model) }
        }
        ModelCard(R.string.coach_model, models.coach, { it.coachAbout }) { model ->
            core.send { it.setCoachModel(model) }
        }
    }
    GroupRow(
        stringResource(R.string.coach_page),
        stringResource(R.string.coach_page_line),
        onOpenAbout,
    )
    if (state.hasKey || costs.total > 0) CostCard(costs)
    if (entering && state.newKey == NewKey.Saved) entering = false
    if (entering) {
        KeySheet(
            stringResource(R.string.claude_key),
            stringResource(R.string.claude_key_workspace),
            stringResource(R.string.claude_key_checking),
            state.newKey,
            onSave = claude::save,
            onClose = {
                entering = false
                claude.clearNewKey()
            },
        )
    }
}

@Composable
private fun KeyCard(state: ClaudeState, onEnter: () -> Unit, onRemove: () -> Unit) {
    var removing by rememberSaveable { mutableStateOf(false) }
    HuginCard {
        Text(
            stringResource(if (state.hasKey) R.string.claude_connected else R.string.claude_no_key),
            style = MaterialTheme.typography.titleMedium,
        )
        if (state.isKeyUnreadable) ProblemText(stringResource(R.string.claude_key_unreadable))
        About(
            stringResource(if (state.hasKey) R.string.key_about else R.string.claude_no_key_about)
        )
        if (state.hasKey) {
            Row(
                Modifier.padding(top = Space.gap),
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                DeleteButton(stringResource(R.string.key_remove)) { removing = true }
                OutlinedButton(onEnter, Modifier.weight(1f).heightIn(min = Space.touchTarget)) {
                    Text(stringResource(R.string.key_new))
                }
            }
        } else {
            Button(
                onEnter,
                Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
            ) {
                Text(stringResource(R.string.key_enter))
            }
        }
    }
    if (removing) {
        DeleteDialog(
            stringResource(R.string.claude_key_remove_question),
            onDelete = onRemove,
            onClose = { removing = false },
            action = stringResource(R.string.key_remove),
        )
    }
}

@Composable
private fun ModelCard(
    @StringRes title: Int,
    model: ClaudeModel,
    about: (ClaudeModel) -> Int,
    onPick: (ClaudeModel) -> Unit,
) {
    HuginCard {
        Text(stringResource(title), style = MaterialTheme.typography.titleMedium)
        PillFlow(ClaudeModel.entries, model, { stringResource(it.label) }, onPick)
        About(stringResource(about(model)))
    }
}

@Composable
private fun CostCard(costs: ClaudeCosts) {
    HuginCard {
        Text(stringResource(R.string.claude_costs), style = MaterialTheme.typography.titleMedium)
        Text(
            stringResource(R.string.claude_costs_month, costText(costs.month)),
            style = MaterialTheme.typography.bodyLarge,
        )
        Text(
            stringResource(R.string.claude_costs_total, costText(costs.total)),
            style = MaterialTheme.typography.bodyLarge,
        )
        About(stringResource(R.string.claude_costs_about))
    }
}

@get:StringRes
private val ClaudeModel.label: Int
    get() =
        when (this) {
            ClaudeModel.SONNET -> R.string.claude_sonnet
            ClaudeModel.OPUS -> R.string.claude_opus
            ClaudeModel.HAIKU -> R.string.claude_haiku
        }

@get:StringRes
private val ClaudeModel.about: Int
    get() =
        when (this) {
            ClaudeModel.SONNET -> R.string.claude_sonnet_about
            ClaudeModel.OPUS -> R.string.claude_opus_about
            ClaudeModel.HAIKU -> R.string.claude_haiku_about
        }

@get:StringRes
private val ClaudeModel.coachAbout: Int
    get() =
        when (this) {
            ClaudeModel.SONNET -> R.string.coach_sonnet_about
            ClaudeModel.OPUS -> R.string.coach_opus_about
            ClaudeModel.HAIKU -> R.string.coach_haiku_about
        }
