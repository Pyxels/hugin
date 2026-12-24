package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MovingScreens
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanTypicalWorkout

private const val LIST = "list"

/** The form of one that has no id yet. */
private const val NEW = "new"

/** The typical weeks, and over them the form of one. */
@Composable
fun TypicalWeeksScreen(core: Core, onBack: () -> Unit) {
    var open by rememberSaveable { mutableStateOf(LIST) }
    MovingScreens(
        open,
        previous = LIST.takeIf { open != LIST },
        onBack = { open = LIST },
        id = { it },
        direction = { _, to -> if (to == LIST) -1 else 1 },
    ) { shown ->
        if (shown == LIST) {
            TypicalWeeks(core, onBack, onOpen = { open = it })
        } else {
            TypicalWeekForm(
                core,
                shown.takeIf { it != NEW },
                // One that is saved after it was left must not close the next.
                onBack = { if (open == shown) open = LIST },
            )
        }
    }
}

@Composable
private fun TypicalWeeks(core: Core, onBack: () -> Unit, onOpen: (String) -> Unit) {
    val weeks = core.query { it.planTypicalWeeks() }?.value
    Scaffold { padding ->
        LazyColumn(
            Modifier.fillMaxSize().padding(padding),
            contentPadding = PaddingValues(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            item("header") { SubHeader(stringResource(R.string.plan_typical_weeks), onBack) }
            if (weeks == null) return@LazyColumn
            if (weeks.isEmpty()) {
                item("none") {
                    HuginCard(Modifier.movingRow(this)) {
                        NoneText(stringResource(R.string.plan_typical_weeks_about))
                    }
                }
            }
            items(weeks, key = { it.id }) { week ->
                HuginCard(Modifier.movingRow(this), onClick = { onOpen(week.id) }) {
                    Text(week.draft.name, style = MaterialTheme.typography.titleMedium)
                    val workouts = week.draft.workouts.map { it.short() }
                    if (workouts.isNotEmpty()) Caption(workouts.joinToString(" \u00B7 "))
                }
            }
            item("add") {
                Button(
                    { onOpen(NEW) },
                    Modifier.movingRow(this).fillMaxWidth().heightIn(min = Space.touchTarget),
                ) {
                    Text(stringResource(R.string.plan_typical_week_new))
                }
            }
        }
    }
}

/** Tue Run */
@Composable
private fun PlanTypicalWorkout.short(): String =
    stringResource(R.string.plan_weekday_workout, weekday.short(), stringResource(kind.label))
