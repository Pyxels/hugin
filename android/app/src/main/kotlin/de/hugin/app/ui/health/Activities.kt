package de.hugin.app.ui.health

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.cardRow
import de.hugin.app.ui.components.movingRow
import de.hugin.app.ui.duration
import de.hugin.app.ui.long
import de.hugin.app.ui.shortWithWeekday
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.Activity
import de.hugin.bridge.Sport
import java.time.LocalDate
import java.time.YearMonth
import kotlin.math.roundToInt

/** The latest activities on Health. [none] stands for an empty list. */
@Composable
fun ActivitiesCard(
    activities: List<Activity>,
    today: LocalDate,
    none: String,
    onOpenAll: () -> Unit,
) {
    if (activities.isEmpty()) {
        HuginCard {
            Label(stringResource(R.string.activities))
            NoneText(none)
        }
        return
    }
    HuginCard(
        contentPadding =
            PaddingValues(
                start = Space.card,
                top = Space.tight,
                end = Space.card,
                bottom = Space.tight,
            )
    ) {
        Column {
            Row(
                Modifier.fillMaxWidth()
                    .clip(CircleShape)
                    .clickable(role = Role.Button, onClick = onOpenAll)
                    .heightIn(min = Space.touchTarget),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Label(stringResource(R.string.activities))
                Text(
                    stringResource(R.string.activities_all),
                    color = Palette.accent,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
            MovingRows(activities, { it.id }, above = Space.tight) {
                ActivityRow(it, it.day?.named(today))
            }
        }
    }
}

/** Every activity, a card for each month. */
@Composable
fun ActivitiesScreen(core: Core, onBack: () -> Unit) {
    val activities = core.query { it.activities() }?.value
    val months = remember(activities) { activities?.groupBy { it.day?.let(YearMonth::from) } }
    Scaffold { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Box(Modifier.padding(Space.screen)) {
                SubHeader(stringResource(R.string.activities), onBack)
            }
            if (months == null) return@Column
            LazyColumn(
                contentPadding =
                    PaddingValues(
                        start = Space.screen,
                        end = Space.screen,
                        bottom = Space.screen,
                    )
            ) {
                months.forEach { (month, activities) ->
                    item(key = month.toString(), contentType = "month") {
                        Text(
                            month?.long().orEmpty(),
                            Modifier.movingRow(this)
                                .padding(horizontal = Space.tight, vertical = Space.gap),
                            style = MaterialTheme.typography.titleMedium,
                        )
                    }
                    itemsIndexed(
                        activities,
                        key = { _, activity -> activity.id },
                        contentType = { _, _ -> "activity" },
                    ) { i, activity ->
                        ActivityRow(
                            activity,
                            activity.day?.shortWithWeekday(),
                            Modifier.movingRow(this)
                                .cardRow(i == 0, i == activities.lastIndex)
                                .padding(
                                    start = Space.card,
                                    top = if (i == 0) Space.gap else 0.dp,
                                    end = Space.card,
                                    bottom = if (i == activities.lastIndex) Space.gap else 0.dp,
                                ),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ActivityRow(activity: Activity, day: String?, modifier: Modifier = Modifier) {
    val details =
        listOfNotNull(
            day,
            activity.metres?.let { distance(it) },
            activity.minutes?.let { duration(it) },
        )
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = Space.touchTarget)
            .padding(vertical = Space.tight)
            .semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(IconSize.mark).background(Palette.track, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                painterResource(activity.sport.icon()),
                contentDescription = null,
                Modifier.size(IconSize.small),
                tint = Palette.text,
            )
        }
        Column(Modifier.weight(1f)) {
            Text(
                activity.name ?: stringResource(R.string.activity),
                style = MaterialTheme.typography.bodyLarge,
            )
            Caption(details.joinToString(" \u00B7 "))
        }
        activity.kcal?.let {
            Text(
                stringResource(R.string.food_kcal, it.toDouble()),
                style = MaterialTheme.typography.labelLarge,
            )
        }
    }
}

@Composable
private fun distance(metres: Double): String =
    if (metres.roundToInt() < 1000) stringResource(R.string.activity_metres, metres)
    else stringResource(R.string.activity_km, metres / 1000)

@DrawableRes
fun Sport.icon(): Int =
    when (this) {
        Sport.RUN -> R.drawable.ic_run
        Sport.WALK -> R.drawable.ic_steps
        Sport.RIDE -> R.drawable.ic_bike
        Sport.SWIM -> R.drawable.ic_water
        Sport.STRENGTH -> R.drawable.ic_dumbbell
        Sport.OTHER -> R.drawable.ic_pulse
    }
