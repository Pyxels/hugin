package de.hugin.app.ui.targets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.QuietButton
import de.hugin.app.ui.plan.CircleIcon
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.plan.text
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.TrainingDay
import java.time.LocalDate

/** The question whether calories follow training, with what that changes on the [days] ahead. */
@Composable
fun FollowTrainingCard(core: Core, days: List<TrainingDay>, today: LocalDate) {
    HuginCard {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            if (!isLargeFont()) CircleIcon(R.drawable.ic_flame, tint = Palette.accent)
            Column(Modifier.weight(1f)) {
                Text(
                    stringResource(R.string.training_question),
                    style = MaterialTheme.typography.titleMedium,
                )
                val changed = days.text()
                val text = stringResource(R.string.training_question_about, changed)
                val shown = buildAnnotatedString {
                    append(text)
                    val start = text.indexOf(changed)
                    addStyle(
                        SpanStyle(Palette.text, fontWeight = FontWeight.Bold),
                        start,
                        start + changed.length,
                    )
                }
                Text(shown, color = Palette.muted, style = MaterialTheme.typography.titleSmall)
            }
        }
        Row(Modifier.padding(top = Space.tight), Arrangement.spacedBy(Space.gap)) {
            QuietButton(
                stringResource(R.string.training_no),
                onClick = { core.send { it.setCaloriesFollowTraining(false, today) } },
                Modifier.weight(1f),
            )
            QuietButton(
                stringResource(R.string.training_yes),
                onClick = { core.send { it.setCaloriesFollowTraining(true, today) } },
                Modifier.weight(1f),
                isMain = true,
            )
        }
    }
}
