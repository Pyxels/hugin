package de.hugin.app.ui.plan

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.DISABLED_ALPHA
import de.hugin.app.ui.duration
import de.hugin.app.ui.letter
import de.hugin.app.ui.long
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.theme.WeekMark
import de.hugin.bridge.PlanColumn
import de.hugin.bridge.PlanColumnPart
import de.hugin.bridge.PlanMove
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.PlanPartState
import de.hugin.bridge.PlanWorkoutKind
import java.time.LocalDate
import java.time.temporal.ChronoUnit
import kotlinx.coroutines.flow.first

/** How large the columns of days are drawn. Every width and height of them comes from here. */
class ColumnLook(
    val width: Dp,
    /** Of the highest one. */
    val height: Dp,
    val corner: Dp,
    val cap: Dp,
    val hasIcons: Boolean = false,
) {
    companion object {
        /** The week on the training screen, one line of numbers above each column. */
        val Week =
            ColumnLook(
                WeekMark.column,
                WeekMark.height,
                WeekMark.corner,
                WeekMark.cap,
                hasIcons = true,
            )

        /** Before and after a change. */
        val Tall =
            ColumnLook(
                WeekMark.column,
                WeekMark.tall,
                WeekMark.corner,
                WeekMark.cap,
                hasIcons = true,
            )

        /** Today, Health and the usual week. */
        val Card =
            ColumnLook(
                WeekMark.cardColumn,
                WeekMark.cardHeight,
                WeekMark.cardCorner,
                WeekMark.cardCap,
            )

        val Month =
            ColumnLook(
                WeekMark.monthColumn,
                WeekMark.monthHeight,
                WeekMark.cardCorner,
                WeekMark.cardCap,
            )
    }
}

/** Whether it takes up time: not what was missed or skipped. */
private val PlanColumnPart.counts: Boolean
    get() = state != PlanPartState.MISSED && state != PlanPartState.SKIPPED

/** What is done or to do, from the ground up. A rest has nothing to draw. */
private val PlanColumn.drawn: List<PlanColumnPart>
    get() = parts.filter { it.kind != PlanWorkoutKind.REST }

private val PlanColumn.isHard: Boolean
    get() = parts.any { it.isHard && it.counts }

private fun ColumnLook.height(part: PlanColumnPart): Dp {
    val least = if (part.isHard && part.counts) cap * 2 + ChartMark.segmentGap else cap
    return maxOf(height * part.share.toFloat(), least)
}

private fun ColumnLook.height(column: PlanColumn): Dp {
    val parts = column.drawn
    if (parts.isEmpty()) return WeekMark.rest
    return parts.fold(ChartMark.segmentGap * (parts.size - 1)) { sum, part -> sum + height(part) }
}

@DrawableRes
private fun PlanColumnPart.mark(): Int? =
    when (state) {
        PlanPartState.PLANNED -> if (isRace) R.drawable.ic_flag else kind.icon
        PlanPartState.DONE -> R.drawable.ic_check
        PlanPartState.MISSED -> R.drawable.ic_close
        PlanPartState.WAITING -> R.drawable.ic_sync
        PlanPartState.UNKNOWN -> R.drawable.ic_minus
        PlanPartState.SKIPPED -> null
    }

/**
 * A day from the ground up, or a line for one without anything. [before] stands behind it, dashed,
 * as far as it was higher. [isToday] puts a ring around it.
 */
@Composable
fun DayBar(
    column: PlanColumn,
    look: ColumnLook,
    modifier: Modifier = Modifier,
    before: PlanColumn? = null,
    isToday: Boolean = false,
    restColor: Color = Palette.track,
) {
    val parts = column.drawn
    val marks = parts.map { part ->
        part.mark()?.takeIf { look.hasIcons }?.let { painterResource(it) }
    }
    val height = maxOf(look.height(column), before?.let { look.height(it) } ?: 0.dp)
    val hasRing = isToday && parts.isNotEmpty()
    val ring = WeekMark.ring + ChartMark.line
    // The ring goes over the ground: all columns stand on one line.
    Canvas(modifier.padding(top = if (hasRing) ring else 0.dp).size(look.width, height)) {
        if (before != null && before.drawn.isNotEmpty()) drawBefore(look, look.height(before))
        if (parts.isEmpty()) {
            val rest = WeekMark.rest.toPx()
            drawRoundRect(
                restColor,
                Offset(0f, size.height - rest),
                Size(size.width, rest),
                CornerRadius(rest / 2),
            )
        }
        var bottom = size.height
        parts.forEachIndexed { index, part ->
            val top = bottom - look.height(part).toPx()
            drawPart(part, look, marks[index], top, bottom)
            bottom = top - ChartMark.segmentGap.toPx()
        }
        if (hasRing) {
            val away = WeekMark.ring.toPx() + ChartMark.line.toPx() / 2
            val top = size.height - look.height(column).toPx() - away
            drawRoundRect(
                Palette.accent,
                Offset(-away, top),
                Size(size.width + away * 2, size.height + away - top),
                CornerRadius(look.corner.toPx() + WeekMark.ring.toPx()),
                Stroke(ChartMark.line.toPx()),
            )
        }
    }
}

private fun DrawScope.drawBefore(look: ColumnLook, height: Dp) {
    val top = size.height - height.toPx()
    drawBox(look, Palette.track, top, size.height)
    drawDashed(look, top, size.height)
}

private fun DrawScope.drawBox(look: ColumnLook, color: Color, top: Float, bottom: Float) =
    drawRoundRect(
        color,
        Offset(0f, top),
        Size(size.width, bottom - top),
        CornerRadius(minOf(look.corner.toPx(), (bottom - top) / 2)),
    )

private fun DrawScope.drawDashed(look: ColumnLook, top: Float, bottom: Float) {
    val dashes = floatArrayOf(WeekMark.dash.toPx(), WeekMark.dashGap.toPx())
    drawOutline(look, top, bottom, PathEffect.dashPathEffect(dashes))
}

private fun DrawScope.drawOutline(
    look: ColumnLook,
    top: Float,
    bottom: Float,
    effect: PathEffect? = null,
) {
    val line = (if (look.hasIcons) ChartMark.line else ChartMark.dayMarkLine).toPx()
    drawRoundRect(
        Palette.outline,
        Offset(line / 2, top + line / 2),
        Size(size.width - line, bottom - top - line),
        CornerRadius(minOf(look.corner.toPx(), (bottom - top) / 2)),
        Stroke(line, pathEffect = effect),
    )
}

private fun DrawScope.drawPart(
    part: PlanColumnPart,
    look: ColumnLook,
    mark: Painter?,
    from: Float,
    bottom: Float,
) {
    var top = from
    val gap = ChartMark.segmentGap.toPx()
    if (part.isHard && part.counts) {
        drawBox(look, Palette.effortHard, top, top + look.cap.toPx())
        top += look.cap.toPx() + gap
    }
    val moved = (look.height * part.movedShare.toFloat()).toPx()
    if (moved > 0 && part.counts) {
        val end = minOf(top + moved, bottom)
        drawMoved(Offset(0f, top), Size(size.width, end - top), look.corner.toPx())
        top = end + gap
    }
    if (top >= bottom) return
    val content =
        when (part.state) {
            PlanPartState.DONE -> {
                drawBox(look, Palette.accent, top, bottom)
                Palette.onAccent
            }
            PlanPartState.MISSED -> {
                drawBox(look, Palette.surface, top, bottom)
                drawDashed(look, top, bottom)
                Palette.muted
            }
            PlanPartState.SKIPPED -> {
                drawBox(look, Palette.track, top, bottom)
                drawOutline(look, top, bottom)
                val inset = look.corner.toPx()
                drawLine(
                    Palette.outline,
                    Offset(inset, bottom - inset),
                    Offset(size.width - inset, top + inset),
                    ChartMark.dayMarkLine.toPx(),
                )
                return
            }
            PlanPartState.PLANNED,
            PlanPartState.WAITING,
            PlanPartState.UNKNOWN -> {
                val color =
                    when {
                        part.isRace -> Palette.text
                        part.kind.isOnFoot -> Palette.accentSoft
                        else -> Palette.otherSport
                    }
                drawBox(look, color, top, bottom)
                if (part.isRace) Palette.surface else Palette.text
            }
        }
    if (mark == null || bottom - top < WeekMark.iconFrom.toPx()) return
    val icon = WeekMark.icon.toPx()
    // Near the ground, so that those of the week stand in a line.
    val y = maxOf(bottom - icon - look.corner.toPx(), (top + bottom - icon) / 2)
    translate((size.width - icon) / 2, minOf(y, bottom - icon)) {
        with(mark) { draw(Size(icon, icon), colorFilter = ColorFilter.tint(content)) }
    }
}

/**
 * The seven [columns] of a week with their times. The [chosen] one lies on a ground of its own, a
 * tap gives the day to [onPick]. Without anything planned at all each day to come has a plus, as in
 * a week that is [isEdited]. [moves] are drawn below.
 */
@Composable
fun WeekColumns(
    columns: List<PlanColumn>,
    today: LocalDate?,
    chosen: LocalDate,
    onPick: (LocalDate) -> Unit,
    moves: List<PlanMove> = listOf(),
    isEdited: Boolean = false,
) {
    val isEmpty = columns.all { it.drawn.isEmpty() }
    Column {
        Row(
            Modifier.fillMaxWidth()
                // As high for every week, for the cards below to stay where they are.
                .heightIn(min = WeekMark.height + WeekMark.above + WeekMark.below)
                .height(IntrinsicSize.Max)
                .selectableGroup()
        ) {
            columns.forEach { column ->
                val isToday = column.day == today
                DayColumn(
                    column.day,
                    isToday,
                    column.day == chosen,
                    column.spoken(isToday),
                    onPick,
                ) {
                    val isAhead = today != null && column.day >= today
                    Above(column, hasPlus = isEdited || isEmpty && isAhead)
                    DayBar(column, ColumnLook.Week, isToday = isToday)
                }
            }
        }
        moves.forEach { MoveArrow(it, columns.first().day) }
    }
}

/** One of the seven: [content] stands on the ground, and the weekday is below it. */
@Composable
private fun RowScope.DayColumn(
    day: LocalDate,
    isToday: Boolean,
    isChosen: Boolean,
    description: String,
    onPick: (LocalDate) -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    Box(Modifier.weight(1f).fillMaxHeight(), contentAlignment = Alignment.BottomCenter) {
        // Behind the content, so its round corners do not cut off a wide "50 min+".
        Box(
            Modifier.matchParentSize()
                .clip(MaterialTheme.shapes.small)
                .background(if (isChosen) Palette.ground else Color.Transparent)
                .selectable(isChosen, role = Role.Button) { onPick(day) }
                .semantics { contentDescription = description }
        )
        Column(
            Modifier.clearAndSetSemantics {}.padding(top = Space.gap, bottom = Space.tight),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            content()
            Weekday(day, isToday, isChosen, Modifier.padding(top = Space.gap))
        }
    }
}

@Composable
private fun Weekday(day: LocalDate, isToday: Boolean, isChosen: Boolean, modifier: Modifier) {
    Text(
        day.dayOfWeek.short(),
        modifier
            .background(if (isToday) Palette.text else Color.Transparent, CircleShape)
            .padding(horizontal = Space.tight, vertical = ChartMark.line),
        color =
            when {
                isToday -> Palette.surface
                isChosen -> Palette.text
                else -> Palette.muted
            },
        fontWeight = if (isToday || isChosen) FontWeight.ExtraBold else FontWeight.SemiBold,
        maxLines = 1,
        softWrap = false,
        style = MaterialTheme.typography.bodySmall,
    )
}

/** Off or hard, and how long the day is, or that it has nothing. */
@Composable
private fun Above(column: PlanColumn, hasPlus: Boolean) {
    val drawn = column.drawn
    val isGone = drawn.isNotEmpty() && drawn.none { it.counts }
    if (column.timeOff != null && drawn.isNotEmpty() && !isGone) {
        Small(stringResource(R.string.plan_off), FontWeight.SemiBold, Palette.muted)
    } else if (column.isHard) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(ChartMark.line),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            EffortIcon(isHard = true, size = IconSize.inline)
            Small(stringResource(R.string.plan_hard), FontWeight.ExtraBold)
        }
    }
    val text =
        when {
            (drawn.isEmpty() || isGone) && column.timeOff != null ->
                stringResource(R.string.plan_off)
            drawn.isEmpty() && column.race != null -> stringResource(R.string.plan_race)
            drawn.isEmpty() && hasPlus -> {
                Icon(
                    painterResource(R.drawable.ic_plus),
                    contentDescription = null,
                    Modifier.padding(bottom = Space.gap).size(IconSize.small),
                    tint = Palette.muted,
                )
                return
            }
            drawn.isEmpty() -> stringResource(R.string.plan_rest)
            isGone && drawn.any { it.state == PlanPartState.SKIPPED } ->
                stringResource(R.string.plan_outcome_skipped)
            else -> column.sizeText() ?: return Gap()
        }
    Small(
        text,
        if (drawn.isEmpty()) FontWeight.SemiBold else FontWeight.Bold,
        if (drawn.isEmpty() || isGone) Palette.muted else Palette.text,
    )
    Gap()
}

@Composable private fun Gap() = Spacer(Modifier.height(Space.tight))

@Composable
private fun Small(text: String, weight: FontWeight, color: Color = Palette.text) {
    Text(
        text,
        Modifier.wrapContentWidth(unbounded = true),
        color = color,
        fontWeight = weight,
        maxLines = 1,
        overflow = TextOverflow.Visible,
        softWrap = false,
        style = MaterialTheme.typography.bodySmall,
    )
}

/** From this many days on the words fit into the line. */
private const val WIDE = 3

/** From the missed day to the one its time went to. */
@Composable
private fun MoveArrow(move: PlanMove, monday: LocalDate) {
    val from = ChronoUnit.DAYS.between(monday, move.from).toInt()
    val to = ChronoUnit.DAYS.between(monday, move.to).toInt()
    val days = to - from
    if (days <= 0) return
    val amount = move.amount.text() ?: return
    val text = stringResource(R.string.plan_moved, amount)
    val description =
        stringResource(
            R.string.plan_moved_spoken,
            text,
            move.from.dayOfWeek.long(),
            move.to.dayOfWeek.long(),
        )
    Row(
        Modifier.fillMaxWidth()
            .padding(top = ChartMark.line, bottom = Space.tight)
            .clearAndSetSemantics { contentDescription = description }
    ) {
        Spacer(Modifier.weight(from + 0.5f))
        Column(
            Modifier.weight(days.toFloat()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(contentAlignment = Alignment.BottomCenter) {
                Arrow(Modifier.fillMaxWidth().padding(bottom = Space.tight))
                if (days >= WIDE) {
                    MovedText(
                        text,
                        Modifier.background(Palette.surface).padding(horizontal = Space.tight),
                    )
                }
            }
            if (days < WIDE) MovedText(text)
        }
        Spacer(Modifier.weight(7 - to - 0.5f))
    }
}

@Composable
private fun MovedText(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier.wrapContentWidth(unbounded = true),
        color = Palette.muted,
        fontWeight = FontWeight.SemiBold,
        maxLines = 1,
        style = MaterialTheme.typography.bodySmall,
    )
}

@Composable
private fun Arrow(modifier: Modifier) {
    Canvas(modifier.height(IconSize.small)) {
        val head = ChartMark.dot.toPx()
        val round = Space.tight.toPx()
        val line =
            Path().apply {
                moveTo(0f, 0f)
                lineTo(0f, size.height - round)
                quadraticTo(0f, size.height, round, size.height)
                lineTo(size.width - round, size.height)
                quadraticTo(size.width, size.height, size.width, size.height - round)
                lineTo(size.width, 0f)
                moveTo(size.width - head, head)
                lineTo(size.width, 0f)
                lineTo(size.width + head, head)
            }
        val stroke = Stroke(ChartMark.dayMarkLine.toPx(), cap = StrokeCap.Round)
        drawPath(line, Palette.outline, style = stroke)
    }
}

/** The week in small on a card, which says in words what it shows. */
@Composable
fun SmallWeek(
    columns: List<PlanColumn>,
    today: LocalDate?,
    hasLetters: Boolean = true,
    isSample: Boolean = false,
) {
    Row(
        Modifier.clearAndSetSemantics {}.alpha(if (isSample) DISABLED_ALPHA else 1f),
        horizontalArrangement = Arrangement.spacedBy(Space.tight),
        verticalAlignment = Alignment.Bottom,
    ) {
        columns.forEach { column ->
            val isToday = column.day == today
            Column(
                Modifier.width(WeekMark.cardColumn),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(Space.tight),
            ) {
                DayBar(column, ColumnLook.Card, isToday = isToday)
                if (hasLetters) Letter(column.day, isToday)
            }
        }
    }
}

@Composable
private fun Letter(day: LocalDate, isToday: Boolean) {
    Box(
        Modifier.requiredSize(IconSize.small)
            .background(if (isToday) Palette.text else Color.Transparent, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            day.dayOfWeek.letter(),
            color = if (isToday) Palette.surface else Palette.muted,
            fontWeight = if (isToday) FontWeight.ExtraBold else FontWeight.SemiBold,
            overflow = TextOverflow.Visible,
            softWrap = false,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

/** A week [before] a change and [after] it, with what each day then has under it. */
@Composable
fun BeforeAndAfter(
    before: List<PlanColumn>,
    after: List<PlanColumn>,
    today: LocalDate?,
    modifier: Modifier = Modifier,
    look: ColumnLook = ColumnLook.Tall,
) {
    Row(modifier.fillMaxWidth().height(IntrinsicSize.Max)) {
        before.zip(after).forEach { (old, new) ->
            val isToday = old.day == today
            val isGone = old.drawn.isNotEmpty() && new.drawn.isEmpty()
            val description = changeSpoken(old, new)
            Column(
                Modifier.weight(1f).fillMaxHeight().clearAndSetSemantics {
                    contentDescription = description
                },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Bottom,
            ) {
                DayBar(
                    new,
                    look,
                    before = old.takeIf { it.drawn != new.drawn },
                    restColor = if (isGone) Palette.outline else Palette.track,
                )
                Weekday(old.day, isToday, isChosen = false, Modifier.padding(top = Space.gap))
                Change(old, new)
            }
        }
    }
}

/** 35 min over what it was, or that it stays the same. Two lines for each day, to be as high. */
@Composable
private fun Change(before: PlanColumn, after: PlanColumn) {
    val old = before.sizeOrKind()
    val new = after.sizeOrKind()
    // Another effort for the same time.
    val effort =
        after.drawn.any { it.isHard }.takeIf { isHard -> isHard != before.drawn.any { it.isHard } }
    val isOther = before.drawn.map { it.kind } != after.drawn.map { it.kind }
    val isSame = before.drawn == after.drawn || (old == new && effort == null && !isOther)
    Column(
        Modifier.padding(top = ChartMark.line),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Small(
            new ?: if (isSame) "" else stringResource(R.string.plan_rest),
            if (isSame) FontWeight.SemiBold else FontWeight.ExtraBold,
            if (isSame) Palette.muted else Palette.text,
        )
        Text(
            when {
                isSame && old == null -> ""
                isSame -> stringResource(R.string.plan_same)
                isOther && old == new ->
                    after.drawn.map { stringResource(it.kind.label) }.distinct().joinToString()
                old == new ->
                    stringResource(if (effort == true) R.string.plan_hard else R.string.plan_easy)
                else -> old.orEmpty()
            },
            color = Palette.muted,
            maxLines = 1,
            overflow = TextOverflow.Visible,
            softWrap = false,
            textDecoration =
                if (isSame || old == new || old == null) null else TextDecoration.LineThrough,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

/**
 * Saturday: long run, 2 h 10, then long run, 1 h 30. One under another where columns do not fit.
 */
@Composable
fun ChangedDays(before: List<PlanColumn>, after: List<PlanColumn>) {
    before.zip(after).forEach { (old, new) ->
        val was = old.inWords()
        val then = new.inWords()
        if (was == then) return@forEach
        Column(Modifier.semantics(mergeDescendants = true) {}) {
            Text(old.day.dayOfWeek.long(), style = MaterialTheme.typography.titleMedium)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(Space.tight),
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                About(was)
                Icon(
                    painterResource(R.drawable.ic_arrow_right),
                    stringResource(R.string.plan_then),
                    Modifier.size(IconSize.small),
                    tint = Palette.muted,
                )
                Text(then, style = MaterialTheme.typography.titleSmall)
            }
        }
    }
}

/** Long run, 1 h 30 */
@Composable
private fun PlanColumn.inWords(): String =
    if (drawn.isEmpty()) stringResource(R.string.plan_rest)
    else
        drawn
            .map {
                val title = stringResource(workoutTitle(it.kind, it.isHard, it.isLong))
                val size = sizeText(it.knownMinutes, it.metres)
                listOfNotNull(race?.takeIf { _ -> it.isRace } ?: title, size).joinToString()
            }
            .joinToString()

/** 50 min+ where some of it has no time, as short as a column needs it. */
@Composable
private fun PlanColumn.sizeText(): String? =
    sizeText(minutes, metres)?.let {
        if (isLeast) stringResource(R.string.plan_at_least_short, it) else it
    }

/** At least 50 min */
@Composable
fun PlanColumn.longSizeText(): String? =
    sizeText(minutes, metres)?.let {
        if (isLeast) stringResource(R.string.plan_at_least, it) else it
    }

/** 50 min, or 8 km while no time is known. */
@Composable
private fun sizeText(minutes: UInt?, metres: UInt?): String? =
    minutes?.let { duration(it) } ?: metres?.let { PlanNumber.WORKOUT_DISTANCE.valueText(it) }

private val PlanColumnPart.knownMinutes: UInt?
    get() = minutes.takeIf { !isGuess && it > 0u }

/** Its size, or what it is without one; null for a rest. */
@Composable
private fun PlanColumn.sizeOrKind(): String? {
    val first = drawn.firstOrNull() ?: return null
    return sizeText() ?: stringResource(if (first.isRace) R.string.plan_race else first.kind.label)
}

/** Thursday, was hard run, 50 minutes, planned, then easy run, 50 minutes, planned */
@Composable
private fun changeSpoken(before: PlanColumn, after: PlanColumn): String {
    val day = before.day.dayOfWeek.long()
    if (before.drawn == after.drawn) {
        return stringResource(R.string.plan_same_spoken, day, before.what())
    }
    return stringResource(R.string.plan_change_spoken, day, before.what(), after.what())
}

/** Thursday, today, hard run, 50 minutes, planned */
@Composable
fun PlanColumn.spoken(isToday: Boolean): String =
    listOfNotNull(
            day.dayOfWeek.long(),
            stringResource(R.string.plan_today_spoken).takeIf { isToday },
            about(),
        )
        .joinToString()

/** The same without its day. */
@Composable
fun PlanColumn.about(): String =
    listOfNotNull(
            race.takeIf { parts.none { it.isRace } },
            timeOff?.let { timeOffSpoken(it) },
            // The race goes on.
            what().takeUnless { drawn.isEmpty() && race != null },
            note,
        )
        .joinToString()

@Composable
private fun PlanColumn.what(): String =
    if (drawn.isEmpty()) stringResource(R.string.plan_rest).inside()
    else drawn.map { it.spoken(race) }.joinToString()

@Composable
private fun PlanColumnPart.spoken(race: String?): String =
    listOfNotNull(
            race?.takeIf { isRace } ?: stringResource(workoutTitle(kind, isHard, isLong)).inside(),
            knownMinutes?.let { minutesSpoken(it.toInt()) }
                ?: metres?.let { PlanNumber.WORKOUT_DISTANCE.valueText(it) },
            stringResource(state.word),
            stringResource(R.string.plan_moved_here_spoken).takeIf { movedShare > 0 },
        )
        .joinToString()

/** 50 minutes, or 2 hours 10 minutes */
@Composable
private fun minutesSpoken(minutes: Int): String {
    val hours = minutes / 60
    val rest = minutes % 60
    return listOfNotNull(
            hours
                .takeIf { it > 0 }
                ?.let { pluralStringResource(R.plurals.plan_hours_spoken, it, it) },
            rest
                .takeIf { it > 0 || hours == 0 }
                ?.let { pluralStringResource(R.plurals.plan_minutes_spoken, it, it) },
        )
        .joinToString(" ")
}

@get:StringRes
val PlanPartState.word: Int
    get() =
        when (this) {
            PlanPartState.PLANNED -> R.string.plan_state_planned
            PlanPartState.DONE -> R.string.plan_state_done
            PlanPartState.MISSED -> R.string.plan_state_missed
            PlanPartState.SKIPPED -> R.string.plan_state_skipped
            PlanPartState.WAITING -> R.string.plan_state_waiting
            PlanPartState.UNKNOWN -> R.string.plan_state_unknown
        }
