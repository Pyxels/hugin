package de.hugin.app.ui.food

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.dayAt
import java.time.LocalDateTime

/** The plate on its own, from where it is only a bar or a row. */
@Composable
fun PlateScreen(
    core: Core,
    logger: FoodLogger,
    now: LocalDateTime,
    onBack: () -> Unit,
    onAddFood: (MealOnDay) -> Unit,
) {
    val today = dayAt(now)
    val loaded = core.query(now) { it.plateView(today, now) }
    var edit by rememberSaveable { mutableStateOf<PlateEdit?>(null) }
    val snackbar = remember { SnackbarHostState() }
    LogMessages(logger, snackbar)
    Scaffold(snackbarHost = { SnackbarHost(snackbar) }) { padding ->
        if (loaded == null) return@Scaffold
        val plate = loaded.value
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            SubHeader(
                stringResource(R.string.plate),
                onBack,
                about = plate?.balance?.kcal?.leftAfter?.let { afterPlateText(it) },
            )
            if (plate == null) HuginCard { NoneText(stringResource(R.string.plate_none)) }
            else {
                PlateCard(
                    core,
                    logger,
                    plate,
                    today,
                    onEdit = { edit = it },
                    onAddFood = { onAddFood(MealOnDay(plate.place)) },
                )
            }
        }
    }
    loaded?.let { PlateSheets(core, logger, it.value, edit, now, onClose = { edit = null }) }
}
