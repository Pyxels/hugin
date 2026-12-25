package de.hugin.app.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.checkins.title
import de.hugin.app.ui.plan.isLargeFont
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.HealthGauge

/**
 * A value on its normal range: the name with what it is [about], the [gauge] and the value, or in
 * large type below each other. Without a value there is a dash. TalkBack says [spoken].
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
            Modifier.clip(MaterialTheme.shapes.small)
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
    if (isLargeFont()) {
        Column(body, verticalArrangement = Arrangement.spacedBy(Space.tight)) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                title(Modifier.weight(1f))
                number(Modifier)
            }
            GaugeBar(gauge, isOld = isOld)
        }
        return
    }
    Row(
        body,
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        title(Modifier.weight(1f))
        GaugeBar(gauge, Modifier.width(ChartMark.gaugeWidth), isOld)
        number(Modifier.widthIn(min = ChartMark.valueWidth))
    }
}
