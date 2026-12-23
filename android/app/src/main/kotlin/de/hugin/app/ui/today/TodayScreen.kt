package de.hugin.app.ui.today

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.ui.components.BottomBar
import de.hugin.app.ui.components.MainHeader
import de.hugin.app.ui.long
import de.hugin.app.ui.theme.Space
import de.hugin.app.ui.weight.WeightCard
import java.time.LocalDateTime

@Composable
fun TodayScreen(core: Core, now: LocalDateTime, onAdd: () -> Unit, onOpenWeight: () -> Unit) {
    val today = now.toLocalDate()
    Scaffold(bottomBar = { BottomBar(onAdd) }) { padding ->
        Column(
            Modifier.fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(padding)
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            MainHeader(stringResource(greeting(now.hour)), today.long())
            WeightCard(core, today, onOpenWeight)
        }
    }
}

private fun greeting(hour: Int) =
    when (hour) {
        in 5..11 -> R.string.greeting_morning
        in 12..17 -> R.string.greeting_afternoon
        else -> R.string.greeting_evening
    }
