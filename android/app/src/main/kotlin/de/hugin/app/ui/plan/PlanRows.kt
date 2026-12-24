package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanDateDraft
import de.hugin.bridge.PlanOutcome
import de.hugin.bridge.PlanWorkout
import de.hugin.bridge.PlanWorkoutDraft
import java.time.LocalDate

/**
 * A planned workout with what was added for others, what was planned if it is no longer that, and
 * its [outcome].
 */
@Composable
fun WorkoutRow(
    workout: PlanWorkout,
    outcome: PlanOutcome?,
    onClick: (() -> Unit)? = null,
) {
    val more: @Composable () -> Unit = {
        workout.added?.text()?.let { Caption(it) }
        workout.plannedText()?.let { Caption(it) }
        outcome?.let { OutcomeLine(it) }
    }
    val draft = workout.draft
    val race = workout.race
    if (race != null) {
        PlanRow(R.drawable.ic_trophy, race, draft.details(), draft.note, onClick, more)
        return
    }
    WorkoutRow(
        if (workout.isEased) draft.copy(note = null) else draft,
        more = more,
        onClick = onClick,
    )
}

/**
 * A workout, or one of a typical week, where one can be the long one. Without [onClick] the card
 * around it is the button.
 */
@Composable
fun WorkoutRow(
    workout: PlanWorkoutDraft,
    isLong: Boolean = false,
    more: @Composable () -> Unit = {},
    onClick: (() -> Unit)? = null,
) {
    val long = if (isLong) listOf(stringResource(R.string.plan_long)) else listOf()
    PlanRow(
        workout.kind.icon,
        stringResource(workout.kind.label),
        long + workout.details(),
        workout.note,
        onClick,
        more,
    )
}

@Composable
fun DateRow(date: PlanDateDraft, today: LocalDate, onClick: () -> Unit) {
    PlanRow(date.kind.icon, date.name, date.details(today), date.note, onClick)
}

@Composable
fun PlanRow(
    @DrawableRes icon: Int,
    title: String,
    details: List<String>,
    note: String?,
    onClick: (() -> Unit)?,
    more: @Composable () -> Unit = {},
) {
    val button =
        if (onClick == null) Modifier
        else
            Modifier.clip(MaterialTheme.shapes.small)
                .clickable(role = Role.Button, onClick = onClick)
    Row(
        button
            .fillMaxWidth()
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight)
            .semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RowIcon(icon)
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            if (details.isNotEmpty()) Caption(details.joinToString(" \u00B7 "))
            note?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
            more()
        }
    }
}

@Composable
fun RowIcon(@DrawableRes icon: Int) {
    Box(
        Modifier.size(IconSize.mark).background(Palette.track, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = Palette.text,
        )
    }
}
