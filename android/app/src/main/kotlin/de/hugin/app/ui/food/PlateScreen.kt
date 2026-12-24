package de.hugin.app.ui.food

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import de.hugin.app.Core
import de.hugin.app.FoodLogger
import de.hugin.app.LogMessage
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.DeleteButton
import de.hugin.app.ui.components.DeleteDialog
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.MovingRows
import de.hugin.app.ui.components.NoneText
import de.hugin.app.ui.components.ProgressBar
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.DayTarget
import de.hugin.bridge.FoodEntry
import de.hugin.bridge.Meal
import de.hugin.bridge.Plate
import de.hugin.bridge.PlateEntrySheet
import de.hugin.bridge.startAmount
import java.time.LocalDateTime
import kotlin.math.abs

/**
 * The least height of the screen for a total that stays in place, in dp at normal font size. In
 * landscape it would leave no room for the foods.
 */
private const val PINNED_HEIGHT = 480

/**
 * The foods that are collected but not logged, below what they add up to. "Log" writes them to
 * [picked], the day and meal of Add food; null while the clock decides.
 */
@Composable
fun PlateScreen(
    core: Core,
    logger: FoodLogger,
    picked: MealOnDay?,
    now: LocalDateTime,
    onBack: () -> Unit,
) {
    val today = now.toLocalDate()
    val meal = picked ?: remember(now) { placesAt(now) }.first()
    val plate = core.query(meal.day, today) { it.plate(meal.day, today) }?.value
    var opened by rememberSaveable { mutableStateOf<String?>(null) }
    var clearing by rememberSaveable { mutableStateOf(false) }
    val snackbar = remember { SnackbarHostState() }
    val scroll = rememberScrollState()
    LogMessages(logger, snackbar)
    Scaffold(
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = {
            Buttons(
                hasFoods = plate?.entries.orEmpty().isNotEmpty(),
                isLogging = logger.isLogging,
                meal = meal.meal,
                onClear = { clearing = true },
                onLog = { logger.logPlate(meal.day, meal.meal, today) },
            )
        },
    ) { padding ->
        if (plate == null) return@Scaffold
        val total =
            @Composable { modifier: Modifier ->
                Column(modifier, verticalArrangement = Arrangement.spacedBy(Space.gap)) {
                    SubHeader(stringResource(R.string.plate), onBack) {
                        if (meal.day != today) OtherDay(meal.day)
                    }
                    TotalsCard(plate.totals, footer = { plate.target?.let { Left(it) } })
                }
            }
        val density = LocalDensity.current
        val height = LocalWindowInfo.current.containerSize.height
        val isPinned = height / density.density / density.fontScale >= PINNED_HEIGHT
        Column(Modifier.fillMaxSize().padding(padding)) {
            if (isPinned) {
                total(
                    Modifier.padding(horizontal = Space.screen)
                        .padding(top = Space.screen, bottom = Space.gap)
                )
            }
            Column(
                Modifier.weight(1f)
                    .verticalScroll(scroll)
                    .padding(horizontal = Space.screen)
                    .padding(
                        top = if (isPinned) 0.dp else Space.screen,
                        bottom = Space.screen,
                    ),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                if (!isPinned) total(Modifier)
                Foods(plate, onOpen = { opened = it.id })
            }
        }
    }
    // The sheet gets Back itself only once its window is up.
    BackHandler(opened != null) { opened = null }
    opened?.let {
        key(it) { PlateEntrySheet(core, logger, it, onClose = { opened = null }) }
    }
    if (clearing) {
        DeleteDialog(
            stringResource(R.string.plate_clear_question),
            onDelete = {
                core.send { it.clearPlate() }
                onBack()
            },
            onClose = { clearing = false },
            action = stringResource(R.string.plate_clear),
        )
    }
}

/** What the day has left once the plate is logged to it. */
@Composable
private fun Left(target: DayTarget) {
    ProgressBar(target.share, Modifier.padding(top = Space.tight))
    Text(
        stringResource(
            if (target.left < 0) R.string.plate_over else R.string.plate_left,
            abs(target.left).toDouble(),
        ),
        style = MaterialTheme.typography.labelLarge,
    )
}

@Composable
private fun Foods(plate: Plate, onOpen: (FoodEntry) -> Unit) {
    HuginCard(contentPadding = PaddingValues(horizontal = Space.card, vertical = Space.gap)) {
        Column {
            Appearing(plate.entries.isEmpty()) { NoneText(stringResource(R.string.plate_none)) }
            MovingRows(plate.entries, { it.id }) { entry ->
                EntryRow(entry, onClick = { onOpen(entry) })
            }
        }
    }
}

@Composable
private fun Buttons(
    hasFoods: Boolean,
    isLogging: Boolean,
    meal: Meal,
    onClear: () -> Unit,
    onLog: () -> Unit,
) {
    Surface(color = Palette.surface, shadowElevation = Space.lift) {
        Row(
            Modifier.fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = Space.screen, vertical = Space.tight),
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (hasFoods) DeleteButton(stringResource(R.string.plate_clear), onClear)
            Button(
                onLog,
                Modifier.weight(1f).heightIn(min = Space.touchTarget),
                enabled = hasFoods && !isLogging,
            ) {
                Text(
                    stringResource(R.string.plate_log_to, stringResource(meal.label)),
                    textAlign = TextAlign.Center,
                )
            }
        }
    }
}

/** Changes the amount of a food on the plate or takes it off. Both can be undone. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlateEntrySheet(core: Core, logger: FoodLogger, id: String, onClose: () -> Unit) {
    val loaded = core.query(id) { it.plateEntrySheet(id) }?.value
    // The sheet closes as it was: what a write changed or took off never shows in it.
    var first by remember { mutableStateOf<PlateEntrySheet?>(null) }
    val entry = first ?: loaded?.also { first = it } ?: return
    val food = entry.food
    val input = rememberAmountInput(entry.amount)
    val writer = rememberSheetWriter(core, onClose)

    val amount = input.amount
    fun save() {
        if (amount == null) return
        writer.writeAndClose({
            if (amount != entry.amount)
                logger.offerUndo(
                    LogMessage.Changed(food.id, food.name, food.base, amount, entry.amount, id)
                )
        }) {
            it.updatePlateEntry(id, amount)
        }
    }

    HuginSheet(onClose, writer.state) {
        Text(
            food.name,
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
        AmountFields(
            writer.state,
            food,
            input,
            entry.portions,
            writer.error,
            onChange = { writer.error = null },
            onUnit = {
                input.set(startAmount(food.base, it))
                writer.error = null
            },
            onDone = ::save,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            DeleteButton(stringResource(R.string.ingredient_remove)) {
                writer.writeAndClose({ logger.offerUndo(LogMessage.TakenOff(food.name, id)) }) {
                    it.takeOffPlate(listOf(id))
                }
            }
            Button(
                ::save,
                Modifier.weight(1f).heightIn(min = Space.touchTarget),
                enabled = amount != null,
            ) {
                Text(stringResource(R.string.save))
            }
        }
    }
}
