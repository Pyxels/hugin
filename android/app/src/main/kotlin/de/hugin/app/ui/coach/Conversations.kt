package de.hugin.app.ui.coach

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import de.hugin.app.Coach
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NewMark
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.costText
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.timeOrDay
import de.hugin.bridge.CoachRow
import java.time.LocalDate

private const val TITLE_LINES = 2

/** Every conversation, to go on with or to delete. */
@Composable
fun Conversations(
    core: Core,
    coach: Coach,
    today: LocalDate,
    onBack: () -> Unit,
    onOpen: (id: String) -> Unit,
) {
    val rows = core.query { it.coachConversations() }?.value
    var deleting by rememberSaveable { mutableStateOf<String?>(null) }
    Scaffold { padding ->
        LazyColumn(
            Modifier.fillMaxSize().padding(padding).ignoringTapsAfter(rows?.size, SETTLE_MILLIS),
            contentPadding = PaddingValues(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            item("header") { SubHeader(stringResource(R.string.coach_conversations), onBack) }
            if (rows == null) return@LazyColumn
            if (rows.isEmpty()) {
                item("none") {
                    HuginCard(Modifier.movingRow(this)) {
                        NoneText(stringResource(R.string.coach_conversations_none))
                    }
                }
            }
            items(rows, key = { it.id }) { row ->
                ConversationCard(
                    row,
                    today,
                    onOpen = { onOpen(row.id) },
                    onDelete = { deleting = row.id },
                    Modifier.movingRow(this),
                )
            }
        }
    }
    deleting?.let { id ->
        DeleteDialog(
            stringResource(R.string.coach_delete_question),
            onDelete = { coach.delete(id) },
            onClose = { deleting = null },
        )
    }
}

@Composable
private fun ConversationCard(
    row: CoachRow,
    today: LocalDate,
    onOpen: () -> Unit,
    onDelete: () -> Unit,
    modifier: Modifier,
) {
    HuginCard(
        modifier,
        onOpen,
        PaddingValues(start = Space.card, top = Space.gap, end = Space.gap, bottom = Space.gap),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(
                Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(Space.tight),
            ) {
                Text(
                    row.title,
                    maxLines = TITLE_LINES,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.bodyLarge,
                )
                val cost = if (row.cost > 0) costText(row.cost) else null
                Caption(listOfNotNull(timeOrDay(row.at, today), cost).joinToString(" \u00B7 "))
            }
            if (row.isNew) NewMark()
            IconButton(onDelete, Modifier.size(Space.touchTarget)) {
                Icon(
                    painterResource(R.drawable.ic_delete),
                    stringResource(R.string.delete),
                    Modifier.size(IconSize.large),
                    tint = Palette.error,
                )
            }
        }
    }
}
