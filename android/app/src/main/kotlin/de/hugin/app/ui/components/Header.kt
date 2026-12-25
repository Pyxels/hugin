package de.hugin.app.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import de.hugin.app.R
import de.hugin.app.ui.feedback.FeedbackButton
import de.hugin.app.ui.feedback.isFeedbackOn
import de.hugin.app.ui.theme.IconSize
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space

/**
 * The header of a main screen: the feather, the title, a line under it and [action] at the end or
 * below.
 */
@Composable
fun MainHeader(
    title: String,
    subtitle: String? = null,
    isError: Boolean = false,
    action: @Composable RowScope.() -> Unit = {},
) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Space.tight),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Feather()
        TitleAndAction(action) {
            Text(
                title,
                Modifier.semantics { heading() },
                style = MaterialTheme.typography.headlineMedium,
            )
            subtitle?.let {
                Text(
                    it,
                    color = if (isError) Palette.error else Palette.muted,
                    style = MaterialTheme.typography.titleSmall,
                )
            }
        }
    }
}

/**
 * The header of a screen that opens over a main one, with a [mark] after its title. [action] sits
 * at the end or below. One that [isForm] is closed instead.
 */
@Composable
fun SubHeader(
    title: String,
    onBack: () -> Unit,
    about: String? = null,
    isForm: Boolean = false,
    mark: @Composable () -> Unit = {},
    action: @Composable RowScope.() -> Unit = {},
) {
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (isForm) RoundButton(R.drawable.ic_close, stringResource(R.string.cancel), onBack)
        else RoundButton(R.drawable.ic_back, stringResource(R.string.back), onBack)
        TitleAndAction(action, isForm) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    title,
                    Modifier.weight(1f, fill = false).semantics { heading() },
                    style = MaterialTheme.typography.titleLarge,
                )
                mark()
            }
            about?.let { Caption(it) }
        }
    }
}

/**
 * What every header has beside its mark or first button. The feedback button is always last.
 * Without it, that of a form leaves all the width to its title and [action].
 */
@Composable
fun RowScope.TitleAndAction(
    action: @Composable RowScope.() -> Unit = {},
    isForm: Boolean = false,
    title: @Composable ColumnScope.() -> Unit,
) {
    if (isForm && !isFeedbackOn()) {
        Column(Modifier.weight(1f), content = title)
        action()
        return
    }
    StartAndEnd(
        Modifier.weight(1f),
        end = {
            FlowRow(
                Modifier.padding(start = Space.gap),
                horizontalArrangement = Arrangement.spacedBy(Space.gap, Alignment.End),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                action()
                FeedbackButton()
            }
        },
        start = title,
    )
}

/** The mark fills the middle 56 of the launcher foreground's 108 units. */
private const val FOREGROUND_TO_MARK = 108f / 56f

@Composable
private fun Feather() {
    Box(Modifier.size(IconSize.mark), contentAlignment = Alignment.Center) {
        Icon(
            painterResource(R.drawable.ic_launcher_foreground),
            contentDescription = null,
            Modifier.requiredSize(IconSize.mark * FOREGROUND_TO_MARK),
            tint = Palette.text,
        )
    }
}
