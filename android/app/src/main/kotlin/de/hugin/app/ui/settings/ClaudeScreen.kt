package de.hugin.app.ui.settings

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.collapse
import androidx.compose.ui.semantics.expand
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Claude
import de.hugin.app.ClaudeKey
import de.hugin.app.ClaudeState
import de.hugin.app.Core
import de.hugin.app.NewKey
import de.hugin.app.R
import de.hugin.app.isToAll
import de.hugin.app.query
import de.hugin.app.ui.ClaudeNote
import de.hugin.app.ui.ClaudeSends
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.CardsBelow
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.PillFlow
import de.hugin.app.ui.costText
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.ClaudeCosts
import de.hugin.bridge.ClaudeModel
import java.time.LocalDate
import kotlinx.coroutines.launch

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
    val scroll = rememberScrollState()
    val scope = rememberCoroutineScope()
    GroupScreen(
        stringResource(R.string.claude),
        onBack,
        isLoaded = costs != null && models != null && state != null,
        scroll,
    ) {
        val access = state ?: return@GroupScreen
        CardsBelow(listOf(access.agreed.isToAll)) {
            Cards(
                core,
                claude,
                access,
                models ?: return@CardsBelow,
                costs ?: return@CardsBelow,
                onAgree = {
                    claude.agree()
                    // The way to a key takes the place of the list, above the button.
                    scope.launch { scroll.scrollTo(0) }
                },
                onOpenAbout,
            )
        }
    }
}

/** Who reads labels and meals, and who is the coach. */
private class Models(val reading: ClaudeModel, val coach: ClaudeModel)

/**
 * That it is connected and what it cost this month, or what is wrong with the key, for the list of
 * the settings.
 */
@Composable
fun claudeLine(state: ClaudeState, costs: ClaudeCosts): GroupLine =
    when (state.key) {
        ClaudeKey.UNREADABLE ->
            GroupLine(stringResource(R.string.key_line_unreadable), isError = true)
        ClaudeKey.STORED ->
            GroupLine(
                stringResource(R.string.claude_line, costText(costs.month)),
                isError = false,
            )
        ClaudeKey.NONE -> GroupLine(stringResource(R.string.claude_no_key), isError = false)
    }

@Composable
private fun Cards(
    core: Core,
    claude: Claude,
    state: ClaudeState,
    models: Models,
    costs: ClaudeCosts,
    onAgree: () -> Unit,
    onOpenAbout: () -> Unit,
) {
    // Not saved: the typed key is not either.
    var entering by remember { mutableStateOf(false) }
    val onEnter = {
        claude.clearNewKey()
        entering = true
    }
    val hasKey = state.key != ClaudeKey.NONE
    if (!hasKey) NoKeyCard(state.agreed.isToAll, onAgree, onEnter)
    else {
        KeyRow(state.key == ClaudeKey.UNREADABLE, onEnter, onRemove = claude::removeKey)
    }
    GroupRow(
        stringResource(R.string.coach_page),
        stringResource(R.string.coach_page_line),
        onOpenAbout,
    )
    if (hasKey || state.agreed.isToAll) SentRow(state.agreed.isToAll, claude::agree)
    if (hasKey || costs.total > 0) CostCard(costs)
    if (hasKey) Advanced(core, models)
    if (entering && state.newKey == NewKey.Saved) entering = false
    if (entering) {
        KeySheet(
            stringResource(R.string.claude_key_checking),
            state.newKey,
            KeySite.Claude.takeIf { hasKey },
            onSave = claude::save,
            onClose = {
                entering = false
                claude.clearNewKey()
            },
        )
    }
}

/** The way to a key, once the user agreed to what is sent with it. */
@Composable
private fun NoKeyCard(hasAgreed: Boolean, onAgree: () -> Unit, onEnter: () -> Unit) {
    HuginCard {
        Text(stringResource(R.string.claude_no_key), style = MaterialTheme.typography.titleMedium)
        About(stringResource(R.string.claude_no_key_about))
        if (hasAgreed) KeySteps(KeySite.Claude, onPaste = onEnter)
    }
    if (hasAgreed) return
    HuginCard {
        Text(
            stringResource(R.string.claude_note_title),
            style = MaterialTheme.typography.titleMedium,
        )
        ClaudeSends()
        MainButton(
            stringResource(R.string.claude_agree),
            onAgree,
            Modifier.padding(top = Space.tight),
        )
    }
}

@Composable
private fun SentRow(hasAgreed: Boolean, onAgree: () -> Unit) {
    var isOpen by rememberSaveable { mutableStateOf(false) }
    GroupRow(
        stringResource(R.string.claude_note_title),
        stringResource(R.string.claude_note_line),
        onClick = { isOpen = true },
    )
    if (isOpen) {
        ClaudeNote(
            {
                    isOpen = false
                    onAgree()
                }
                .takeUnless { hasAgreed },
            onClose = { isOpen = false },
        )
    }
}

@Composable
private fun KeyRow(isUnreadable: Boolean, onEnter: () -> Unit, onRemove: () -> Unit) {
    var isOpen by rememberSaveable { mutableStateOf(false) }
    GroupRow(
        stringResource(R.string.key),
        stringResource(
            if (isUnreadable) R.string.key_line_unreadable else R.string.claude_connected
        ),
        onClick = { isOpen = true },
        isError = isUnreadable,
    )
    if (isOpen) {
        KeyOptionsSheet(
            R.string.claude_key_remove_question,
            onNew = {
                isOpen = false
                onEnter()
            },
            onRemove = onRemove,
            onClose = { isOpen = false },
        ) {
            if (isUnreadable) About(stringResource(R.string.claude_key_unreadable))
        }
    }
}

/** The models, which few will want to change. Closed it says which they are. */
@Composable
private fun Advanced(core: Core, models: Models) {
    var isOpen by rememberSaveable { mutableStateOf(false) }
    val turn = { isOpen = !isOpen }
    Column {
        GroupRow(
            stringResource(R.string.claude_advanced),
            stringResource(
                R.string.claude_advanced_line,
                stringResource(models.reading.label),
                stringResource(models.coach.label),
            ),
            onClick = turn,
            Modifier.semantics {
                val action = {
                    turn()
                    true
                }
                if (isOpen) collapse(action = action) else expand(action = action)
            },
            isOpen = isOpen,
        )
        Appearing(isOpen, above = Space.gap) {
            ModelCard(R.string.claude_model, models.reading, { it.about }) { model ->
                core.send { it.setClaudeModel(model) }
            }
            ModelCard(R.string.coach_model, models.coach, { it.coachAbout }) { model ->
                core.send { it.setCoachModel(model) }
            }
        }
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
