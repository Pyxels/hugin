package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.asInput
import de.hugin.app.ui.components.AskingSheet
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.DecimalField
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.PillPicker
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.health.Dash
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanActivity
import de.hugin.bridge.PlanClimb
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.planClimbOfIncline

/** Enters, changes or removes the climbing of the activity [id] on a treadmill. */
@Composable
fun ClimbSheet(core: Core, id: Long, onClose: () -> Unit) {
    val start = core.query(id) { it.planActivity(id) }.start(onClose) ?: return
    ClimbFields(core, start, onClose)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ClimbFields(core: Core, activity: PlanActivity, onClose: () -> Unit) {
    val writer = rememberSheetWriter(core, onClose)
    val entered = activity.entered
    val distance = activity.distance
    var isIncline by rememberSaveable {
        mutableStateOf(entered !is PlanClimb.Metres && distance != null)
    }
    val startMetres = (entered as? PlanClimb.Metres)?.climb
    val metres = rememberPlanNumber(PlanNumber.WORKOUT_CLIMB, startMetres)
    val startTyped = (entered as? PlanClimb.Incline)?.percent?.asInput().orEmpty()
    var typed by rememberSaveable { mutableStateOf(startTyped) }
    var removing by rememberSaveable { mutableStateOf(false) }
    val percent = typed.toDoubleOrNull()
    val climb =
        if (isIncline) percent?.let { PlanClimb.Incline(it) }
        else metres.value?.let { PlanClimb.Metres(it) }
    // Of both, for the other one may hold input too.
    val hasInput = typed != startTyped || metres.value != startMetres || metres.problem != null
    AskingSheet(
        hasInput = hasInput && !writer.isDone,
        onClose,
        writer.state,
        footer = {
            SheetButtons(
                writer.error,
                delete = R.string.plan_climb_remove,
                onDelete = if (entered == null) null else ({ removing = true }),
                onSave = {
                    writer.error = if (isIncline) null else metres.problem
                    if (climb == null && writer.error == null) {
                        writer.error = BridgeException.PlanNumberInvalid(PlanNumber.WORKOUT_CLIMB)
                    }
                    if (writer.error == null) {
                        writer.writeAndClose { it.setPlanActivityClimb(activity.id, climb) }
                    }
                },
            )
        },
    ) {
        SheetTitle(stringResource(R.string.plan_climb))
        val about = listOf(activity.title(), activity.day.shortWithWeekday())
        Caption((about + sizes(activity.minutes, distance, climb = null)).joinToString(" \u00B7 "))
        // An incline says nothing without a distance.
        if (distance != null) {
            PillPicker(
                listOf(true, false),
                isIncline,
                label = {
                    stringResource(if (it) R.string.plan_incline else R.string.plan_climb_metres)
                },
                onPick = {
                    isIncline = it
                    writer.error = null
                },
            )
        }
        if (isIncline && distance != null) {
            Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
                val label = stringResource(R.string.plan_incline)
                Label(label)
                DecimalField(
                    typed,
                    label = null,
                    stringResource(R.string.plan_unit_percent),
                    onChange = {
                        typed = it
                        writer.error = null
                    },
                    Modifier.fillMaxWidth().semantics { contentDescription = label },
                    isError = writer.error != null,
                    imeAction = ImeAction.Done,
                )
                // Stands there from the start, for the sheet not to grow while it is typed.
                if (percent == null) Dash(MaterialTheme.typography.bodySmall)
                else
                    Caption(
                        stringResource(
                            R.string.plan_climb_result,
                            PlanNumber.WORKOUT_CLIMB.valueText(
                                planClimbOfIncline(distance, percent)
                            ),
                            PlanNumber.WORKOUT_DISTANCE.valueText(distance),
                        )
                    )
            }
        } else {
            PlanNumberField(metres, writer.error) { writer.error = null }
        }
    }
    if (removing) {
        DeleteDialog(
            stringResource(R.string.plan_climb_remove_question),
            onDelete = {
                writer.writeAndClose { it.setPlanActivityClimb(activity.id, climb = null) }
            },
            onClose = { removing = false },
            action = stringResource(R.string.plan_climb_remove),
        )
    }
}
