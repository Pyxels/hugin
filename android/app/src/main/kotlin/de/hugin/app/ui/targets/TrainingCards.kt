package de.hugin.app.ui.targets

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.duration
import de.hugin.app.ui.plan.BarKey
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.TrainingSuggestion
import de.hugin.bridge.TrainingWeek
import java.time.DayOfWeek
import java.time.LocalDate
import kotlin.math.abs

/** Other calories for a harder or lighter week, to accept or not. */
@Composable
fun TrainingCard(core: Core, suggestion: TrainingSuggestion, today: LocalDate) {
    val isLess = suggestion.kcal < 0
    HuginCard {
        CardLabel(
            R.drawable.ic_run,
            stringResource(
                if (isLess) R.string.training_light_week else R.string.training_hard_week
            ),
        )
        Text(kcalText(suggestion.kcal), style = MaterialTheme.typography.headlineSmall)
        Text(
            daysText(suggestion.days.map { it.day.dayOfWeek to it.kcal }),
            style = MaterialTheme.typography.bodyLarge,
        )
        About(
            stringResource(
                R.string.training_hours,
                duration(suggestion.plannedMinutes),
                duration(suggestion.usualMinutes),
            )
        )
        Answers(
            stringResource(R.string.training_decline),
            onNo = { core.send { it.declineTrainingCalories(suggestion.week, today) } },
            stringResource(if (isLess) R.string.training_eat_less else R.string.training_eat_more),
            onYes = { core.send { it.acceptTrainingCalories(suggestion.week, !isLess, today) } },
        )
    }
}

/** This week with its calories for training, and the way back from them. */
@Composable
fun TrainingWeekCard(week: TrainingWeek, onTakeBack: () -> Unit) {
    val changed = week.days.filter { it.training != 0 }
    HuginCard {
        CardLabel(R.drawable.ic_run, stringResource(R.string.training_week))
        Text(kcalText(week.kcal), style = MaterialTheme.typography.headlineSmall)
        Text(
            daysText(changed.map { it.day to it.training }),
            style = MaterialTheme.typography.bodyLarge,
        )
        TrainingBars(week.days)
        BarKey(
            trainingColor(week.kcal),
            stringResource(if (week.kcal < 0) R.string.training_less else R.string.training_more),
        )
        Column {
            Appearing(week.canBeTakenBack, above = Space.tight) {
                OutlinedButton(
                    onTakeBack,
                    Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                ) {
                    Text(stringResource(R.string.training_take_back))
                }
            }
        }
    }
}

/** 900 kcal more */
@Composable
private fun kcalText(kcal: Int): String =
    stringResource(
        if (kcal < 0) R.string.training_kcal_less else R.string.training_kcal_more,
        abs(kcal).toDouble(),
    )

/** Sat +600 \u00B7 Wed, Thu +150 */
@Composable
private fun daysText(days: List<Pair<DayOfWeek, Int>>): String =
    days
        .groupBy({ (_, kcal) -> kcal }, { (day, _) -> day.short() })
        .map { (kcal, names) ->
            stringResource(R.string.training_days, names.joinToString(), kcal.toDouble())
        }
        .joinToString(" \u00B7 ")
