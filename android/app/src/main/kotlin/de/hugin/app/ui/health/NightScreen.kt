package de.hugin.app.ui.health

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardTitle
import de.hugin.app.ui.components.DayLetters
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.RangeRow
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.columnX
import de.hugin.app.ui.duration
import de.hugin.app.ui.long
import de.hugin.app.ui.plan.drawStripes
import de.hugin.app.ui.settings.GroupScreen
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.withWeekday
import de.hugin.bridge.HealthBedTimes
import de.hugin.bridge.HealthMoment
import de.hugin.bridge.HealthNight
import de.hugin.bridge.HealthNightBar
import de.hugin.bridge.HealthStage
import de.hugin.bridge.HealthStageRow
import java.time.LocalDate
import kotlin.math.abs

/** A night with its stages and times against the nights before. Arrows lead to those beside it. */
@Composable
fun NightScreen(
    core: Core,
    day: LocalDate,
    moment: HealthMoment,
    onBack: () -> Unit,
    onOpenSleep: () -> Unit,
) {
    var shown by rememberSaveable { mutableStateOf(day) }
    val loaded = core.query(shown, moment) { shown to it.healthNight(shown, moment) }
    val (shownDay, page) = loaded?.value ?: return
    GroupScreen(
        stringResource(R.string.sleep),
        onBack,
        about = stringResource(R.string.night_to, shownDay.titleIn(moment.today)),
        action = {
            Arrows(
                R.string.night_before to page?.before,
                R.string.night_after to page?.after,
                onOpen = { shown = it },
            )
        },
    ) {
        if (page == null) {
            HuginCard { NoneText(stringResource(R.string.night_missing_past)) }
            return@GroupScreen
        }
        NightCard(page.night)
        if (page.stages.isNotEmpty()) StagesCard(page.stages)
        page.bedTimes?.let { BedTimesCard(page.night, it) }
        page.sleepNeeded?.let { HuginCard { SleepNeededRow(it, onOpenSleep) } }
    }
}

/** Thursday, 4 March, with the year if it is another one */
fun LocalDate.titleIn(today: LocalDate): String = if (year == today.year) long() else withWeekday()

/** Turn to what comes before and after. One that leads nowhere is off. */
@Composable
fun Arrows(
    before: Pair<Int, LocalDate?>,
    after: Pair<Int, LocalDate?>,
    onOpen: (LocalDate) -> Unit,
) {
    listOf(R.drawable.ic_chevron_left to before, R.drawable.ic_chevron_right to after).forEach {
        (icon, target) ->
        val (text, day) = target
        RoundButton(
            icon,
            stringResource(text),
            { day?.let(onOpen) },
            enabled = day != null,
        )
    }
}

/** 7 h 24 of 7 h 40 needed, and the score */
@Composable
fun SleepNumbers(night: HealthNight, style: TextStyle) {
    val needed = night.needed
    StartAndEnd(
        Modifier.fillMaxWidth(),
        end = {
            night.score?.let {
                Text(
                    stringResource(R.string.sleep_score, it.toInt()),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        },
    ) {
        FlowRow(
            Modifier.semantics(mergeDescendants = true) {},
            horizontalArrangement = Arrangement.spacedBy(Space.tight),
        ) {
            Text(
                duration(night.asleep.toUInt()),
                Modifier.alignByBaseline(),
                style = style,
            )
            if (needed != null) {
                Text(
                    stringResource(R.string.sleep_of_needed, duration(needed.toUInt())),
                    Modifier.alignByBaseline(),
                    color = Palette.muted,
                    style = MaterialTheme.typography.titleSmall,
                )
            }
        }
    }
}

@Composable
private fun NightCard(night: HealthNight) {
    HuginCard {
        SleepNumbers(night, MaterialTheme.typography.displaySmall)
        val short = night.short
        val isShort = short != null && short > 0
        val text = short?.let { shortText(it) }
        NightBar(night.bar, text.takeIf { isShort })
        night.nap?.let {
            Caption(stringResource(R.string.sleep_with_nap, duration(it.toUInt())))
        }
        if (!isShort && text != null) Caption(text)
    }
}

/**
 * The stages one after the other, the nap striped, and a line at the sleep needed. What it was
 * [short] of that stands below the part that is missing.
 */
@Composable
private fun NightBar(bar: HealthNightBar, short: String?) {
    val style =
        MaterialTheme.typography.labelLarge.copy(
            fontSize = MaterialTheme.typography.bodySmall.fontSize
        )
    val text = short?.let { rememberTextMeasurer().measure(it, style) }
    val stages =
        listOf(
                bar.deep to Palette.sleepDeep,
                bar.light to Palette.sleepLight,
                bar.rem to Palette.sleepRem,
            )
            .mapNotNull { (share, color) -> share?.let { it to color } }
            .ifEmpty { listOf(bar.asleep to Palette.sleepLight) }
    val bracket = with(LocalDensity.current) { text?.size?.height?.toDp() }
    val below = bracket?.let { it + Space.gap } ?: ChartMark.segmentGap
    val description = short.orEmpty()
    Canvas(
        Modifier.fillMaxWidth()
            .padding(top = Space.tight)
            .height(IconSize.small + ChartMark.segmentGap + below)
            .clearAndSetSemantics { contentDescription = description }
    ) {
        val top = ChartMark.segmentGap.toPx()
        val height = IconSize.small.toPx()
        val gap = ChartMark.segmentGap.toPx()
        val corner = Radius.barEnd.toPx()
        drawRoundRect(
            Palette.track,
            Offset(0f, top),
            Size(size.width, height),
            CornerRadius(corner),
        )
        var start = 0f
        stages.forEach { (share, color) ->
            val width = size.width * share.toFloat()
            drawRoundRect(
                color,
                Offset(start, top),
                Size((width - gap).coerceAtLeast(0f), height),
                CornerRadius(corner),
            )
            start += width
        }
        start = size.width * bar.asleep.toFloat()
        bar.nap?.let {
            val width = size.width * it.toFloat()
            drawStripes(
                Offset(start, top),
                Size((width - gap).coerceAtLeast(0f), height),
                corner,
                Palette.surface,
                Palette.sleepLight,
                ChartMark.marker,
            )
            start += width
        }
        val needed = bar.needed?.let { size.width * it.toFloat() } ?: return@Canvas
        val line = ChartMark.line.toPx()
        drawRect(Palette.surface, Offset(needed - gap - line, top), Size(line + gap * 2, height))
        drawRect(Palette.text, Offset(needed - line, 0f), Size(line, height + top * 2))
        if (text == null) return@Canvas
        val from = top + height + Space.tight.toPx()
        val to = from + ChartMark.dot.toPx()
        val path =
            Path().apply {
                moveTo(start, from)
                lineTo(start, to)
                lineTo(needed - line / 2, to)
                lineTo(needed - line / 2, from)
            }
        drawPath(path, Palette.outline, style = Stroke(ChartMark.dayMarkLine.toPx()))
        val left = ((start + needed - text.size.width) / 2)
        drawText(
            text,
            Palette.text,
            Offset(left.coerceIn(0f, maxOf(0f, size.width - text.size.width)), to),
        )
    }
}

@Composable
private fun StagesCard(stages: List<HealthStageRow>) {
    HuginCard {
        CardTitle(
            stringResource(R.string.sleep_stages),
            if (stages.any { it.gauge != null }) stringResource(R.string.health_with_normal)
            else null,
        )
        stages.forEach { row ->
            val (name, color) =
                when (row.stage) {
                    HealthStage.DEEP -> R.string.sleep_deep to Palette.sleepDeep
                    HealthStage.LIGHT -> R.string.sleep_light to Palette.sleepLight
                    HealthStage.REM -> R.string.sleep_rem to Palette.sleepRem
                    HealthStage.AWAKE -> R.string.sleep_awake to Palette.sleepAwake
                }
            val text = stringResource(name)
            val value = duration(row.minutes.toUInt())
            RangeRow(
                text,
                about = null,
                row.gauge,
                value,
                stringResource(R.string.sleep_bar, text, value),
            ) {
                Box(Modifier.size(ChartMark.marker).background(color, CircleShape))
            }
        }
    }
}

/** When the last nights began and ended, over the times that are usual. */
@Composable
private fun BedTimesCard(night: HealthNight, times: HealthBedTimes) {
    HuginCard {
        val later = times.later
        CardTitle(
            night.started?.let { stringResource(R.string.sleep_in_bed, it.short()) }.orEmpty(),
            when {
                later == null -> null
                later == 0L -> stringResource(R.string.sleep_as_usual)
                else ->
                    stringResource(
                        if (later > 0) R.string.sleep_later else R.string.sleep_earlier,
                        duration(abs(later).toUInt()),
                    )
            },
        )
        val bands = listOfNotNull(times.bed, times.wake)
        Canvas(Modifier.fillMaxWidth().padding(top = Space.tight).height(ChartMark.nights)) {
            bands.forEach {
                val top = size.height * it.fromShare.toFloat()
                drawRoundRect(
                    Palette.track,
                    Offset(0f, top),
                    Size(size.width, size.height * it.toShare.toFloat() - top),
                    CornerRadius(Radius.barEnd.toPx()),
                )
            }
            val width = ChartMark.barLarge.toPx()
            times.bars.forEachIndexed { index, bar ->
                val from = bar.from ?: return@forEachIndexed
                val to = bar.to ?: return@forEachIndexed
                drawRoundRect(
                    Palette.sleepLight,
                    Offset(
                        columnX(size.width, index, times.bars.size, 0.dp) - width / 2,
                        size.height * from.toFloat(),
                    ),
                    Size(width, size.height * (to - from).toFloat()),
                    CornerRadius(width / 2),
                )
            }
        }
        DayLetters(times.bars.map { it.day })
        val bed = times.bed
        val wake = times.wake
        if (bed != null && wake != null) {
            Caption(
                stringResource(
                    R.string.sleep_usual_times,
                    bed.from.short(),
                    bed.to.short(),
                    wake.from.short(),
                    wake.to.short(),
                )
            )
        }
    }
}
