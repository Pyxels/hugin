package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.components.mondayOf
import de.hugin.app.ui.components.weekPage
import de.hugin.app.ui.dayAndMonth
import de.hugin.app.ui.long
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanFloor
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanPicture
import de.hugin.bridge.PlanPreview
import de.hugin.bridge.PlanSizeChange
import de.hugin.bridge.PlanWeekSums
import de.hugin.bridge.planTypicalChange
import de.hugin.bridge.planTypicalPicture
import java.time.LocalDate

/** The hours or km of a week before and after a change, or that nothing is left of them. */
@Composable
private fun SizeChange(size: PlanSizeChange, about: String?) {
    val before = size.before
    val after = size.after
    StartAndEnd(
        Modifier.fillMaxWidth(),
        end = {
            about?.let { Caption(it, Modifier.padding(start = Space.gap)) }
        },
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val style = MaterialTheme.typography.headlineSmall
            if (before != null && before != after) {
                Text(
                    size.number.valueText(before),
                    color = Palette.muted,
                    fontWeight = FontWeight.Normal,
                    style = style,
                )
                Icon(
                    painterResource(R.drawable.ic_arrow_right),
                    stringResource(R.string.plan_then),
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
            }
            Text(
                if (after == null || after == 0u) stringResource(R.string.plan_free)
                else size.number.valueText(after),
                style = style,
            )
        }
    }
}

/** The first week that changes, before and after, with its hours or km over it. */
@Composable
fun WeekPicture(
    preview: PlanPreview,
    today: LocalDate,
    look: ColumnLook = ColumnLook.Tall,
    about: String? = null,
) {
    val picture = preview.pictures.firstOrNull() ?: return
    val week = preview.weeks.find { it.monday == picture.monday }
    val range = weekRange(picture.monday, today)
    val size = week?.size
    if (size != null) SizeChange(size, about ?: range)
    else {
        Label(range)
        about?.let { About(it) }
    }
    Days(picture, today, look)
    if (week != null && week.floors.isNotEmpty()) {
        week.after?.let { FactRow(R.drawable.ic_check, it.leastText(week.least, week.floors)) }
    } else if (week != null && week.fits) {
        val goal = week.after?.draft?.minutes?.let { PlanNumber.WEEK_MINUTES.valueText(it) }
        goal?.let { FactRow(R.drawable.ic_check, stringResource(R.string.plan_week_fits, it)) }
    }
}

/** 3 h 17 is the least, at least 3 h 17 are left, or it does not get shorter, and why. */
@Composable
private fun PlanWeekSums.leastText(least: UInt?, floors: List<PlanFloor>): String {
    val reasons = floors.map {
        when (it) {
            PlanFloor.DONE ->
                stringResource(
                    R.string.plan_floor_done,
                    PlanNumber.WEEK_MINUTES.valueText(done),
                )
            PlanFloor.RACE -> stringResource(R.string.plan_floor_race)
            PlanFloor.OWN -> stringResource(R.string.plan_floor_own)
            PlanFloor.HARD -> stringResource(R.string.plan_floor_hard)
            PlanFloor.LONG -> stringResource(R.string.plan_floor_long)
            PlanFloor.TODAY -> stringResource(R.string.plan_floor_today)
            PlanFloor.HALF -> stringResource(R.string.plan_floor_half)
        }
    }
    if (least == null) return stringResource(R.string.plan_least_km, listed(reasons))
    return stringResource(
        if (lacksTime) R.string.plan_least_left else R.string.plan_least,
        PlanNumber.WEEK_MINUTES.valueText(least),
        listed(reasons),
    )
}

/** The same for a usual week, with the day that has nothing any more. */
@Composable
private fun TypicalPicture(change: PlanTypicalChange, today: LocalDate) {
    val picture = planTypicalPicture(change.before, change.after, mondayOf(weekPage(today)))
    val size = planTypicalChange(change.before, change.after)
    val freed = picture.freedDay?.let { stringResource(R.string.plan_day_off, it.dayOfWeek.long()) }
    if (size != null) SizeChange(size, freed) else freed?.let { About(it) }
    Days(picture, today = null, ColumnLook.Tall)
}

@Composable
private fun Days(picture: PlanPicture, today: LocalDate?, look: ColumnLook) {
    if (areColumnsNarrow()) ChangedDays(picture.before, picture.after)
    else BeforeAndAfter(picture.before, picture.after, today, look = look)
}

/** What changes besides the picture: how many weeks, or new ones, and that own entries stay. */
@Composable
fun MoreWeeks(preview: PlanPreview) {
    val weeks = preview.pictures.size
    if (weeks < 2) return
    HuginCard {
        val last = preview.addedUntil
        val (count, goals) =
            if (last == null)
                pluralStringResource(R.plurals.plan_weeks_change, weeks, weeks) to
                    R.string.plan_goals_stay
            else
                pluralStringResource(R.plurals.plan_weeks_new, weeks, weeks, last.dayAndMonth()) to
                    R.string.plan_weeks_as_usual
        val rows =
            listOf(
                R.drawable.ic_arrow_right to count,
                R.drawable.ic_check to stringResource(goals),
                R.drawable.ic_check to stringResource(R.string.plan_own_stays),
            )
        rows.forEach { (icon, text) -> FactRow(icon, text) }
    }
}

@Composable
fun FactRow(@DrawableRes icon: Int, text: String) {
    Row(
        Modifier.padding(vertical = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = Palette.accent,
        )
        Text(text, style = MaterialTheme.typography.bodyLarge)
    }
}

/** A change of several days before it is made. */
@Composable
fun ProposedScreen(proposed: ProposedChange, changes: PlanChanges, today: LocalDate) {
    var error by remember { mutableStateOf<BridgeException?>(null) }
    val close = { changes.proposed = null }
    PlanPage(
        proposed.title,
        close,
        isForm = true,
        bottom = {
            TwoButtons(
                stringResource(R.string.cancel),
                close,
                stringResource(R.string.save),
                {
                    changes.save(
                        proposed.change,
                        proposed.name,
                        proposed.preview,
                        onError = { error = it },
                        onDone = {
                            close()
                            proposed.onSaved()
                        },
                    )
                },
                enabled = !changes.isWriting,
            )
        },
    ) {
        HuginCard {
            if (proposed.typical != null) TypicalPicture(proposed.typical, today)
            else WeekPicture(proposed.preview, today)
            if (proposed.preview.pictures.isEmpty()) {
                val days = proposed.preview.changedDays.toInt()
                About(pluralStringResource(R.plurals.plan_days_change, days, days))
            }
            proposed.about?.let { About(it) }
        }
        MoreWeeks(proposed.preview)
        error?.let { ErrorText(it.text()) }
    }
}
