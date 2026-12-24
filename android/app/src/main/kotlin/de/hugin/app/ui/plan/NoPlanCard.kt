package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.R
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.theme.Space

/** Offers to start a plan with this week or to import one. */
@Composable
fun NoPlanCard(onStart: () -> Unit, onImport: () -> Unit, onOpenCoach: (() -> Unit)? = null) {
    HuginCard {
        Text(stringResource(R.string.plan_none), style = MaterialTheme.typography.titleMedium)
        About(stringResource(R.string.plan_none_about))
        Button(
            onStart,
            Modifier.padding(top = Space.gap).fillMaxWidth().heightIn(min = Space.touchTarget),
        ) {
            Text(stringResource(R.string.plan_start))
        }
        OutlinedButton(onImport, Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)) {
            Text(stringResource(R.string.plan_import))
        }
        if (onOpenCoach != null) {
            TextButton(onOpenCoach, Modifier.fillMaxWidth().heightIn(min = Space.touchTarget)) {
                Text(stringResource(R.string.coach_ask))
            }
        }
    }
}
