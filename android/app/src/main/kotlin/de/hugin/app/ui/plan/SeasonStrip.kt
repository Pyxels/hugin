package de.hugin.app.ui.plan

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import de.hugin.app.R
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.SeasonMark
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.PlanItem
import de.hugin.bridge.PlanRace
import de.hugin.bridge.PlanWeekRow
import java.time.LocalDate

/** The widest space of a week, for a plan of few. */
private val MostPitch = 20.dp

/** How much of it the bar of a week takes. */
private const val BAR_SHARE = 0.7f

private val FlagShape =
    listOf(0f to 0f, 1f to 0f, 0.75f to 0.3f, 1f to 0.6f, 0.15f to 0.6f, 0.15f to 1f, 0f to 1f)

/** The [next] race over all weeks, and the way to them. */
@Composable
fun SeasonCard(
    items: List<PlanItem>,
    next: PlanRace?,
    shown: LocalDate,
    today: LocalDate,
    onOpen: () -> Unit,
) {
    HuginCard(
        onClick = onOpen,
        contentPadding = PaddingValues(horizontal = Space.card, vertical = Space.gap),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (!isLargeFont()) {
                Icon(
                    painterResource(if (next == null) R.drawable.ic_today else R.drawable.ic_flag),
                    contentDescription = null,
                    Modifier.size(IconSize.small),
                    tint = Palette.text,
                )
            }
            FlowRow(
                Modifier.weight(1f),
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
            ) {
                Text(
                    next?.name ?: stringResource(R.string.plan_season),
                    style = MaterialTheme.typography.titleMedium,
                )
                next?.let {
                    val days = it.daysLeft.toInt()
                    Text(
                        pluralStringResource(R.plurals.plan_in_days, days, days),
                        color = Palette.muted,
                        style = MaterialTheme.typography.titleSmall,
                    )
                }
            }
            Icon(
                painterResource(R.drawable.ic_chevron_right),
                stringResource(R.string.plan_season),
                Modifier.size(IconSize.small),
                tint = Palette.muted,
            )
        }
        SeasonStrip(items, shown, today)
    }
}

/** Every week as a bar, with its races and time off, and the [shown] one marked. */
@Composable
fun SeasonStrip(items: List<PlanItem>, shown: LocalDate, today: LocalDate) {
    val weeks = remember(items) { items.filterIsInstance<PlanItem.Week>().map { it.week } }
    if (weeks.isEmpty()) return
    val measurer = rememberTextMeasurer()
    val caption = MaterialTheme.typography.bodySmall
    val now =
        measurer.measure(
            stringResource(R.string.plan_now),
            caption.copy(fontWeight = FontWeight.ExtraBold),
        )
    val months =
        remember(weeks, caption, measurer) {
            weeks.mapIndexedNotNull { index, week ->
                val month = week.monday.month
                val isFirst = index == 0 || weeks[index - 1].monday.month != month
                if (isFirst) index to measurer.measure(month.short(), caption) else null
            }
        }
    val density = LocalDensity.current
    val words = with(density) { now.size.height.toDp() }
    val nowAt = weeks.indexOfFirst { it.isThisWeek }.takeIf { it >= 0 }
    // How far the word stands over the ground: clear of the bars and flags beside it.
    val nowOver = nowAt?.let { at ->
        weeks.subList(maxOf(at - WORD_REACH, 0), minOf(at + WORD_REACH + 1, weeks.size)).maxOf {
            it.top
        }
    }
    val high = maxOf(weeks.maxOf { it.top }, nowOver?.let { it + ChartMark.marker + words } ?: 0.dp)
    Canvas(Modifier.fillMaxWidth().height(high + ChartMark.dot + words).clearAndSetSemantics {}) {
        val pitch = minOf(size.width / weeks.size, MostPitch.toPx())
        val bar = minOf(pitch * BAR_SHARE, SeasonMark.bar.toPx())
        val ground = high.toPx()
        val full = SeasonMark.height.toPx()
        // Without hours the strip is lower than a full bar.
        val back = minOf(full, ground)
        val round = CornerRadius(bar / 2)
        fun column(index: Int, share: Double, color: Color) {
            val height = maxOf(full * share.toFloat(), bar)
            drawRoundRect(
                color,
                Offset(index * pitch + (pitch - bar) / 2, ground - height),
                Size(bar, height),
                round,
            )
        }
        weeks.forEachIndexed { index, week ->
            val left = index * pitch
            if (week.monday == shown && !week.isThisWeek) {
                drawRoundRect(
                    Palette.track,
                    Offset(left, ground - back),
                    Size(pitch, back),
                    CornerRadius(Radius.barEnd.toPx()),
                )
                drawRoundRect(
                    Palette.accent,
                    Offset(left, ground + ChartMark.line.toPx()),
                    Size(pitch, ChartMark.line.toPx()),
                )
            }
            val done = week.doneShare
            when {
                week.isTimeOff -> {
                    drawRoundRect(
                        Palette.otherSport,
                        Offset(left, ground - back * TIME_OFF_SHARE),
                        Size(pitch, back * TIME_OFF_SHARE),
                        CornerRadius(Radius.barEnd.toPx()),
                    )
                    drawRoundRect(
                        Palette.outline,
                        Offset(left + (pitch - bar) / 2, ground - ChartMark.dot.toPx()),
                        Size(bar, ChartMark.line.toPx()),
                        round,
                    )
                }
                week.isThisWeek -> {
                    column(index, week.share, Palette.accentSoft)
                    if (done != null && done > 0) column(index, done, Palette.accent)
                }
                done != null -> {
                    if (week.share > done) column(index, week.share, Palette.track)
                    if (done > 0) column(index, done, Palette.accent)
                }
                // Nothing is known of it.
                week.sunday < today -> column(index, week.share, Palette.track)
                else -> column(index, week.share, Palette.accentSoft)
            }
            if (week.hasRace) {
                drawFlag(Offset(left + pitch / 2, ground - week.barHeight.toPx()))
            }
        }
        if (nowAt != null && nowOver != null) {
            drawNow(now, (nowAt + 0.5f) * pitch, ground - nowOver.toPx())
        }
        var free = 0f
        months.forEach { (index, text) ->
            val left = (index * pitch).coerceAtMost(size.width - text.size.width)
            if (left < free) return@forEach
            drawText(
                text,
                Palette.muted,
                Offset(left, ground + ChartMark.dot.toPx()),
            )
            free = left + text.size.width + ChartMark.marker.toPx()
        }
    }
}

private const val TIME_OFF_SHARE = 0.6f

/** So many weeks the word for now lies over to each side of its own. */
private const val WORD_REACH = 2

/** More may be done than was planned. */
private val PlanWeekRow.barHeight: Dp
    get() = SeasonMark.height * maxOf(share, doneShare ?: 0.0).toFloat()

private val PlanWeekRow.top: Dp
    get() = barHeight + if (hasRace) SeasonMark.flag else 0.dp

/** Its pole stands on [foot]. */
private fun DrawScope.drawFlag(foot: Offset) {
    val height = SeasonMark.flag.toPx()
    val path = Path()
    FlagShape.forEachIndexed { index, (x, y) ->
        val at = Offset(foot.x + x * height * 0.8f, foot.y - height * (1 - y))
        if (index == 0) path.moveTo(at.x, at.y) else path.lineTo(at.x, at.y)
    }
    path.close()
    drawPath(path, Palette.text)
}

/** The word over a small arrow that points down to the week at [x]. */
private fun DrawScope.drawNow(text: TextLayoutResult, x: Float, bottom: Float) {
    val half = ChartMark.dot.toPx()
    val left = (x - text.size.width / 2).coerceIn(0f, size.width - text.size.width)
    drawText(text, Palette.text, Offset(left, bottom - half * 2 - text.size.height))
    val arrow =
        Path().apply {
            moveTo(x - half, bottom - half * 2)
            lineTo(x + half, bottom - half * 2)
            lineTo(x, bottom - half)
            close()
        }
    drawPath(arrow, Palette.text)
}
