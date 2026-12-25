package de.hugin.app.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxWithConstraintsScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import de.hugin.app.R
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Radius
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthGauge

/** With a larger font "your normal" and "18 min" are wider than their columns. */
private const val LARGEST_BESIDE = 1.3f

/** Whether a name with a mark before it, its range and its value have room beside each other. */
@Composable
private fun BoxWithConstraintsScope.areBeside(hasLead: Boolean): Boolean {
    val font = LocalDensity.current.fontScale
    val name = ChartMark.nameWidth * font
    val lead = if (hasLead) IconSize.small + Space.gap else 0.dp
    val needed = lead + name + ChartMark.gaugeWidth + ChartMark.valueWidth + Space.gap * 2
    return font <= LARGEST_BESIDE && maxWidth >= needed
}

/**
 * With "your normal" over the ranges of each [RangeRow] below, where they stand beside the names.
 */
@Composable
fun RangeTitle(text: String) {
    val normal = stringResource(R.string.health_with_normal)
    BoxWithConstraints {
        if (!areBeside(hasLead = true)) {
            CardTitle(text, normal)
            return@BoxWithConstraints
        }
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.weight(1f)) { CardTitle(text) }
            Box(Modifier.width(ChartMark.gaugeWidth), Alignment.Center) { Caption(normal) }
            Spacer(Modifier.width(ChartMark.valueWidth))
        }
    }
}

/**
 * A value on its normal range: the name with what it is [about], the [gauge] and the value, or the
 * gauge below them where they lack room. Without a value there is a dash. TalkBack says [spoken].
 */
@Composable
fun RangeRow(
    name: String,
    about: String?,
    gauge: HealthGauge?,
    value: String?,
    spoken: String,
    isOld: Boolean = false,
    onClick: (() -> Unit)? = null,
    lead: (@Composable () -> Unit)? = null,
) {
    val button =
        if (onClick == null) Modifier
        else
        // Rounder corners would cut the ends of a gauge below the name.
        Modifier.clip(RoundedCornerShape(Radius.barEnd))
                .clickable(role = Role.Button, onClick = onClick)
                .heightIn(min = Space.touchTarget)
    val title =
        @Composable { modifier: Modifier ->
            Row(
                modifier,
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                lead?.invoke()
                Column {
                    Text(name, style = MaterialTheme.typography.bodyLarge)
                    about?.let { Caption(it) }
                }
            }
        }
    val number =
        @Composable { modifier: Modifier ->
            Text(
                value ?: stringResource(R.string.health_dash),
                modifier,
                color = if (isOld || value == null) Palette.muted else Palette.text,
                textAlign = TextAlign.End,
                style = MaterialTheme.typography.titleMedium,
            )
        }
    val body =
        button.fillMaxWidth().padding(vertical = Space.tight).clearAndSetSemantics {
            contentDescription = spoken
        }
    BoxWithConstraints(body, Alignment.CenterStart) {
        if (!areBeside(hasLead = lead != null)) {
            Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(Space.gap),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    title(Modifier.weight(1f))
                    number(Modifier)
                }
                GaugeBar(gauge, isOld = isOld)
            }
            return@BoxWithConstraints
        }
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            title(Modifier.weight(1f))
            GaugeBar(gauge, Modifier.width(ChartMark.gaugeWidth), isOld)
            number(Modifier.widthIn(min = ChartMark.valueWidth))
        }
    }
}
