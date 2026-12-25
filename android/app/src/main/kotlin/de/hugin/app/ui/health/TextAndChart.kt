package de.hugin.app.ui.health

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import de.hugin.app.R
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.CardLabel
import de.hugin.app.ui.components.DayLetters
import de.hugin.app.ui.components.NeedBar
import de.hugin.app.ui.components.NeedBars
import de.hugin.app.ui.components.labelRoom
import de.hugin.app.ui.duration
import de.hugin.app.ui.plan.BigNumber
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.short
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthSleepNeeded
import kotlin.math.abs

/**
 * What a chart says in [text] beside it, or above it in large type. TalkBack says [spoken] for all
 * of it.
 */
@Composable
fun TextAndChart(
    spoken: String,
    onClick: (() -> Unit)?,
    text: @Composable ColumnScope.() -> Unit,
    chart: @Composable ColumnScope.() -> Unit,
) {
    val button =
        if (onClick == null) Modifier
        else
            Modifier.clip(RoundedCornerShape(Radius.barEnd))
                .clickable(role = Role.Button, onClick = onClick)
    val body =
        button.fillMaxWidth().padding(vertical = Space.tight).clearAndSetSemantics {
            contentDescription = spoken
        }
    if (isLargeFont()) {
        Column(body, verticalArrangement = Arrangement.spacedBy(Space.tight)) {
            text()
            chart()
        }
    } else {
        Row(
            body,
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(TEXT_SHARE), content = text)
            Column(Modifier.weight(1 - TEXT_SHARE), content = chart)
        }
    }
}

private const val TEXT_SHARE = 0.45f

/** The last nights against the sleep needed, and what they were short in all. */
@Composable
fun SleepNeededRow(needed: HealthSleepNeeded, onClick: () -> Unit) {
    val amount = duration(abs(needed.minutes).toUInt())
    val word =
        stringResource(
            if (needed.minutes < 0) R.string.health_more_than_needed else R.string.health_short
        )
    val isEnough = needed.minutes == 0L
    val enough = stringResource(R.string.health_enough)
    val nights = needed.nightsText()
    val name = stringResource(R.string.sleep_needed)
    TextAndChart(
        listOf(name, if (isEnough) enough else "$amount $word", nights).joinToString(),
        onClick,
        text = {
            CardLabel(R.drawable.ic_moon, name)
            if (isEnough) Text(enough, style = MaterialTheme.typography.titleLarge)
            else BigNumber(amount, word)
            Caption(nights)
        },
    ) {
        val label = stringResource(R.string.health_needed).takeUnless { isLargeFont() }
        NeedBars(
            needed.bars.map { NeedBar(it.short, it.gap) },
            ChartMark.needs,
            label = label,
        )
        DayLetters(needed.bars.map { it.day }, label?.let { labelRoom(it) } ?: 0.dp)
    }
}

/** Last 7 nights, or how many of them there are, with the nap */
@Composable
fun HealthSleepNeeded.nightsText(): String {
    val count = nights.toInt()
    val text =
        when {
            nights == of -> pluralStringResource(R.plurals.health_last_nights, count, count)
            isBeginning -> pluralStringResource(R.plurals.health_nights_so_far, count, count)
            else -> stringResource(R.string.health_of_nights, nights.toString(), of.toString())
        }
    return if (hasNap) stringResource(R.string.health_with_nap, text) else text
}
