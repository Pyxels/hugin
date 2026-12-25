package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.Dp
import de.hugin.app.R
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.bridge.PlanColumn
import de.hugin.bridge.PlanColumnPart
import de.hugin.bridge.PlanPartState
import de.hugin.bridge.PlanWorkoutKind
import java.time.LocalDate

/** From here on what else stands beside each other stands below each other. */
private const val LARGE_FONT = 1.5f

/** How often the height of its font "50 min" is long, the widest usual one, with a gap. */
private const val COLUMN_WORDS = 3.4f

@Composable fun isLargeFont(): Boolean = LocalDensity.current.fontScale >= LARGE_FONT

/**
 * Whether seven columns in a card with this [padding] are too narrow for their words. Then the days
 * stand below each other.
 */
@Composable
fun areColumnsNarrow(padding: Dp = Space.card): Boolean {
    val screen = LocalWindowInfo.current.containerSize.width
    val font = MaterialTheme.typography.bodySmall.fontSize
    val fits =
        with(LocalDensity.current) {
            val column = (screen.toDp() - (Space.screen + padding) * 2) / 7
            column >= font.toDp() * COLUMN_WORDS
        }
    return isLargeFont() || !fits
}

/** The days of a week as rows with lying bars, where columns are too narrow. */
@Composable
fun DayList(
    columns: List<PlanColumn>,
    today: LocalDate?,
    chosen: LocalDate,
    onPick: (LocalDate) -> Unit,
) {
    Column(Modifier.selectableGroup()) {
        columns.forEach { column ->
            val isToday = column.day == today
            val isChosen = column.day == chosen
            val description = column.spoken(isToday)
            Column(
                Modifier.fillMaxWidth()
                    .clip(MaterialTheme.shapes.small)
                    .background(if (isChosen) Palette.ground else Color.Transparent)
                    .selectable(isChosen, role = Role.Button) { onPick(column.day) }
                    .heightIn(min = Space.touchTarget)
                    .padding(Space.gap)
                    .clearAndSetSemantics { contentDescription = description },
                verticalArrangement = Arrangement.spacedBy(ChartMark.line),
            ) {
                FlowRow(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        if (isToday) stringResource(R.string.tab_today)
                        else column.day.dayOfWeek.long(),
                        style = MaterialTheme.typography.titleMedium,
                    )
                    val isLeft =
                        column.parts.all {
                            it.state == PlanPartState.MISSED || it.state == PlanPartState.SKIPPED
                        }
                    val isOff = column.timeOff != null
                    val size =
                        listOfNotNull(
                                stringResource(R.string.plan_off).takeIf { isOff },
                                sizeText(column.minutes, column.metres).takeUnless {
                                    isOff && isLeft
                                },
                            )
                            .joinToString(DOT)
                    if (size.isNotEmpty()) Text(size, style = MaterialTheme.typography.labelLarge)
                }
                DayRows(column)
            }
        }
    }
}

@Composable
private fun DayRows(column: PlanColumn) {
    val parts = column.parts.filter { it.kind != PlanWorkoutKind.REST }
    if (parts.isEmpty()) {
        DayRow(
            when {
                column.race != null -> R.drawable.ic_flag
                column.timeOff != null -> R.drawable.ic_suitcase
                else -> R.drawable.ic_moon
            },
            column.race ?: column.timeOff ?: stringResource(R.string.plan_rest),
        )
        return
    }
    parts.forEach { part ->
        val title =
            column.race?.takeIf { part.isRace }
                ?: stringResource(workoutTitle(part.kind, part.isHard, part.isLong))
        val state =
            when {
                part.movedShare > 0 -> R.string.plan_with_moved
                part.state == PlanPartState.PLANNED -> null
                else -> part.state.word
            }
        DayRow(
            when (part.state) {
                PlanPartState.DONE -> R.drawable.ic_check
                PlanPartState.MISSED -> R.drawable.ic_close
                else -> if (part.isRace) R.drawable.ic_flag else part.kind.icon
            },
            listOfNotNull(title, state?.let { stringResource(it) }).joinToString(),
            part.isHard,
        )
        LyingBar(part)
    }
}

@Composable
private fun DayRow(@DrawableRes icon: Int, text: String, isHard: Boolean = false) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painterResource(icon),
            contentDescription = null,
            Modifier.size(IconSize.small),
            tint = Palette.muted,
        )
        Text(
            text,
            Modifier.weight(1f, fill = false),
            color = Palette.muted,
            style = MaterialTheme.typography.titleSmall,
        )
        if (isHard) EffortIcon(isHard = true)
    }
}

@Composable
private fun LyingBar(part: PlanColumnPart) {
    Canvas(Modifier.fillMaxWidth().height(ChartMark.marker)) {
        val end = maxOf(size.width * part.share.toFloat(), size.height)
        val moved = size.width * part.movedShare.toFloat()
        val corner = CornerRadius(size.height / 2)
        val line = ChartMark.dayMarkLine.toPx()
        val gap = ChartMark.segmentGap.toPx()
        val color =
            when (part.state) {
                PlanPartState.DONE -> Palette.accent
                PlanPartState.MISSED,
                PlanPartState.SKIPPED -> {
                    val dashes = floatArrayOf(WeekMark.dash.toPx(), WeekMark.dashGap.toPx())
                    val effect = PathEffect.dashPathEffect(dashes)
                    drawRoundRect(
                        Palette.outline,
                        Offset(line / 2, line / 2),
                        Size(end - line, size.height - line),
                        corner,
                        Stroke(
                            line,
                            pathEffect = effect.takeIf { part.state == PlanPartState.MISSED },
                        ),
                    )
                    return@Canvas
                }
                else ->
                    when {
                        part.isRace -> Palette.text
                        part.kind.isOnFoot -> Palette.accentSoft
                        else -> Palette.otherSport
                    }
            }
        val cap = if (part.isHard) size.height else 0f
        val room = end - moved - cap
        if (room > 0) drawRoundRect(color, Offset.Zero, Size(room, size.height), corner)
        if (moved > 0) drawMoved(Offset(room + gap, 0f), Size(moved - gap, size.height), corner.x)
        if (cap > 0) {
            drawRoundRect(
                Palette.effortHard,
                Offset(end - cap + gap, 0f),
                Size(cap - gap, size.height),
                corner,
            )
        }
    }
}
