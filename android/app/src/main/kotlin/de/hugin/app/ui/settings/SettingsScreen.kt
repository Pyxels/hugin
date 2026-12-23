package de.hugin.app.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Backup
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import java.time.LocalDate

/** One section per subject, each with a title and its cards. */
@Composable
fun SettingsScreen(core: Core, backup: Backup, today: LocalDate, onBack: () -> Unit) {
    val status = core.query(today) { it.backupStatus(today) }
    Scaffold { padding ->
        // Composed with its cards only: an empty column would forget how far it was scrolled.
        if (status == null) return@Scaffold
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(stringResource(R.string.settings), onBack)
            SectionTitle(stringResource(R.string.your_data))
            YourData(backup, status.value, today)
            SectionTitle(stringResource(R.string.food_data))
            FoodData()
        }
    }
}

@Composable
private fun SectionTitle(text: String) {
    Text(
        text,
        Modifier.padding(start = Space.tight, top = Space.tight),
        color = Palette.muted,
        style = MaterialTheme.typography.bodyMedium,
    )
}
