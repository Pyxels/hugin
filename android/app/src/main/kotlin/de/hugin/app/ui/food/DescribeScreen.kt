package de.hugin.app.ui.food

import android.graphics.BitmapFactory
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.annotation.StringRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import de.hugin.app.Core
import de.hugin.app.LabelReader
import de.hugin.app.LogMessage
import de.hugin.app.LoggedName
import de.hugin.app.MealReader
import de.hugin.app.ProductFinder
import de.hugin.app.R
import de.hugin.app.Undoable
import de.hugin.app.query
import de.hugin.app.ui.ClaudeNote
import de.hugin.app.ui.claudeCost
import de.hugin.app.ui.claudeErrorText
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginCard
import de.hugin.app.ui.components.MainButton
import de.hugin.app.ui.components.RoundButton
import de.hugin.app.ui.components.SETTLE_MILLIS
import de.hugin.app.ui.components.ScreenOver
import de.hugin.app.ui.components.SubHeader
import de.hugin.app.ui.components.askingBack
import de.hugin.app.ui.components.ignoringTapsAfter
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.CameraView
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.FoodPlace
import de.hugin.bridge.PlateFirst
import de.hugin.bridge.amountValues
import de.hugin.bridge.dayAt
import de.hugin.bridge.foodNames
import de.hugin.bridge.ingredientTotals
import java.time.LocalDateTime

/**
 * Has Claude list the foods of a meal from a text, a photo or both, to be checked and added to the
 * plate for the [choice].
 */
@Composable
fun DescribeScreen(
    core: Core,
    finder: ProductFinder,
    labels: LabelReader,
    reader: MealReader,
    choice: MealChoice,
    now: LocalDateTime,
    onBack: () -> Unit,
    onAdded: (Undoable) -> Unit,
) {
    var text by rememberSaveable { mutableStateOf("") }
    // The photo is gone when Android ends the app, so the screen has to know that there was one.
    var hasPhoto by rememberSaveable { mutableStateOf(false) }
    // So is the answer that was still to come.
    var isReading by rememberSaveable { mutableStateOf(false) }
    var isPhotographing by rememberSaveable { mutableStateOf(false) }
    // Of the answer; null until there is one, and with it the list.
    var cost by rememberSaveable { mutableStateOf<Double?>(null) }
    val foods = rememberIngredientsInput(emptyList(), isMeal = true)
    val inputScroll = rememberScrollState()
    val listScroll = rememberScrollState()

    val activity = LocalActivity.current
    DisposableEffect(reader) {
        onDispose { if (activity?.isChangingConfigurations != true) reader.clear() }
    }
    LaunchedEffect(reader.photo) { if (reader.photo != null) hasPhoto = true }
    LaunchedEffect(reader.request) {
        val request = reader.request ?: return@LaunchedEffect
        isReading = request.isWaiting
        hasPhoto = reader.photo != null
        val answer = request.answer ?: return@LaunchedEffect
        foods.foods = answer.foods.map { ListedFood(it) }
        cost = answer.cost
        hasPhoto = false
        reader.clear()
    }
    LaunchedEffect(reader.added) { (reader.added as? LogMessage.Added)?.let(onAdded) }

    val hasInput =
        if (cost == null) text.isNotBlank() || reader.photo != null else foods.foods.isNotEmpty()
    val back = askingBack(hasInput, onBack, stringResource(R.string.describe_discard_question))
    val leave = { if (!reader.isAdding) back() }
    BackHandler(reader.isAdding) {}
    val place = choice.meal.place
    fun add(to: FoodPlace, first: PlateFirst? = null) =
        reader.add(foods.list, to, dayAt(now), first)
    ScreenOver(
        isPhotographing,
        onClose = { isPhotographing = false },
        screen = {
            PhotoScreen(
                stringResource(R.string.describe_photograph),
                stringResource(R.string.describe_hint),
                onBack = { isPhotographing = false },
                onPhoto = {
                    // It can still be taken when this is left.
                    if (isPhotographing) reader.photo = it
                    isPhotographing = false
                },
            )
        },
    ) {
        IngredientsEditor(core, finder, labels, foods) {
            val left =
                core.query(choice.meal.day, now) {
                    it.kcalLeft(choice.meal.day, dayAt(now), now)
                }
            val snackbar = remember { SnackbarHostState() }
            var removed by remember { mutableStateOf<RemovedFood?>(null) }
            removed?.let { RemovedMessage(it, foods, snackbar, onEnded = { removed = null }) }
            Page(
                if (cost == null) inputScroll else listScroll,
                snackbar,
                header = {
                    if (cost == null) SubHeader(stringResource(R.string.describe_title), leave)
                    else {
                        MealHeader(choice, left?.value) {
                            RoundButton(R.drawable.ic_close, stringResource(R.string.back), leave)
                        }
                    }
                },
            ) {
                cost?.let {
                    MealList(
                        foods,
                        it,
                        reader,
                        onRemove = { at ->
                            removed = RemovedFood(at, foods.foods[at])
                            foods.remove(at)
                        },
                        onDiscard = leave,
                        onAdd = { add(place) },
                    )
                }
                    ?: MealInput(
                        text,
                        reader,
                        lost =
                            when {
                                hasPhoto && reader.photo == null -> R.string.describe_interrupted
                                isReading && reader.request == null -> R.string.describe_answer_lost
                                else -> null
                            },
                        onText = { text = it },
                        onPhotograph = { isPhotographing = true },
                        onRemovePhoto = {
                            hasPhoto = false
                            reader.photo = null
                        },
                        onCancel = {
                            isReading = false
                            reader.cancel()
                        },
                    )
            }
        }
    }
    val question = reader.question
    PlateQuestionSheet(
        core,
        question?.on,
        question?.to ?: place,
        remember(foods.foods) { LoggedName.Foods(foodNames(foods.list)) },
        now,
        onAnswer = { first -> question?.let { add(it.to, first) } },
        onClose = reader::endQuestion,
    )
}

private class RemovedFood(val at: Int, val food: ListedFood)

/** Says what was removed from the list, with Undo. */
@Composable
private fun RemovedMessage(
    removed: RemovedFood,
    foods: IngredientsInput,
    snackbar: SnackbarHostState,
    onEnded: () -> Unit,
) {
    val text = stringResource(R.string.describe_removed, removed.food.ingredient.food.name)
    val undo = stringResource(R.string.undo)
    LaunchedEffect(removed) {
        val result = snackbar.showSnackbar(text, undo, duration = SnackbarDuration.Long)
        if (result == SnackbarResult.ActionPerformed) foods.insert(removed.at, removed.food)
        onEnded()
    }
}

@Composable
private fun Page(
    scroll: ScrollState,
    snackbar: SnackbarHostState,
    header: @Composable () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    Scaffold(snackbarHost = { SnackbarHost(snackbar) }) { padding ->
        Column(
            Modifier.fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding)
                .imePadding()
                .verticalScroll(scroll)
                .padding(Space.screen),
            verticalArrangement = Arrangement.spacedBy(Space.gap),
        ) {
            header()
            content()
        }
    }
}

/**
 * What Claude gets, what was [lost] of it when the app was closed, and why the last answer came to
 * nothing. The first use tells what is sent.
 */
@Composable
private fun MealInput(
    text: String,
    reader: MealReader,
    @StringRes lost: Int?,
    onText: (String) -> Unit,
    onPhotograph: () -> Unit,
    onRemovePhoto: () -> Unit,
    onCancel: () -> Unit,
) {
    val access by reader.claude.state.collectAsStateWithLifecycle()
    var isAsking by rememberSaveable { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    val photo = reader.photo
    val request = reader.request
    val error = request?.error
    val isWaiting = request?.isWaiting == true
    val hasInput = text.isNotBlank() || photo != null
    LaunchedEffect(hasInput) { if (!hasInput) isAsking = false }
    fun send() {
        focus.clearFocus()
        if (access?.agreed?.food == true) reader.send(text) else isAsking = true
    }

    if (lost != null) HuginCard { Line(stringResource(lost), isError = true) }
    HuginCard {
        OutlinedTextField(
            text,
            onText,
            Modifier.fillMaxWidth(),
            enabled = !isWaiting,
            label = { Text(stringResource(R.string.describe_text)) },
            supportingText = { Text(stringResource(R.string.describe_text_about)) },
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
            shape = MaterialTheme.shapes.small,
        )
    }
    if (photo != null || !isWaiting) {
        HuginCard {
            if (photo != null) Photo(photo)
            if (!isWaiting) {
                PhotographButton(
                    if (photo == null) R.string.describe_photograph else R.string.label_retake,
                    onPhotograph,
                )
                if (photo != null) {
                    TextButton(
                        onRemovePhoto,
                        Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
                    ) {
                        Text(stringResource(R.string.describe_photo_remove))
                    }
                }
            }
        }
    }
    if (error != null) {
        HuginCard {
            Line(
                if (error is BridgeException.ClaudeNothingFound)
                    stringResource(R.string.describe_nothing_found)
                else claudeErrorText(error),
                isError = true,
            )
            if (error.claudeCost > 0) Cost(error.claudeCost, R.string.describe_cost)
        }
    }
    if (isWaiting) {
        HuginCard { Waiting(onCancel, R.string.describe_reading) }
    } else {
        Button(
            ::send,
            Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
            enabled = access != null && hasInput,
        ) {
            Text(stringResource(R.string.describe_send))
        }
    }
    // Android can end the app, and with it the photo, while this is open.
    if (isAsking && hasInput) {
        ClaudeNote(
            onAgree = {
                isAsking = false
                reader.claude.agree()
                reader.send(text)
            },
            onClose = { isAsking = false },
        )
    }
}

@Composable
private fun ColumnScope.Photo(jpeg: ByteArray) {
    val picture =
        remember(jpeg) {
            // Half of what is sent is still sharp on the screen.
            val half = BitmapFactory.Options().apply { inSampleSize = 2 }
            BitmapFactory.decodeByteArray(jpeg, 0, jpeg.size, half)?.asImageBitmap()
        } ?: return
    Image(
        picture,
        stringResource(R.string.describe_photo),
        Modifier.align(Alignment.CenterHorizontally)
            .heightIn(max = CameraView.height)
            .clip(MaterialTheme.shapes.small),
    )
}

/** The foods to check, what they hold together, and what the answer cost. A name swaps the food. */
@Composable
private fun MealList(
    foods: IngredientsInput,
    cost: Double,
    reader: MealReader,
    onRemove: (Int) -> Unit,
    onDiscard: () -> Unit,
    onAdd: () -> Unit,
) {
    HuginCard(Modifier.border(ChartMark.line, Palette.accent, MaterialTheme.shapes.medium)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                stringResource(R.string.describe_check),
                Modifier.weight(1f).semantics { heading() },
                style = MaterialTheme.typography.titleMedium,
            )
            TextButton(onDiscard) { Text(stringResource(R.string.describe_discard)) }
        }
        if (foods.foods.isEmpty()) Caption(stringResource(R.string.describe_none))
        Column(Modifier.ignoringTapsAfter(foods.foods.size, SETTLE_MILLIS)) {
            foods.foods.forEachIndexed { at, food ->
                ListedRow(
                    food,
                    onSwap = { foods.pick(swapped = at) },
                    onAmount = { foods.edited = at },
                    onRemove = { onRemove(at) },
                )
            }
            AddRow { foods.pick() }
        }
        if (foods.foods.isNotEmpty()) Caption(stringResource(R.string.describe_swap_hint))
        Cost(cost, R.string.describe_cost)
        val totals = remember(foods.foods) { ingredientTotals(foods.list) }
        Total(totals.kcal, totals.protein, totals.carbs, totals.fat)
        (reader.added as? LogMessage.Refused)?.let { ErrorText(it.error.text()) }
        MainButton(
            stringResource(R.string.plate_add),
            onAdd,
            enabled = foods.foods.isNotEmpty() && !reader.isAdding,
        )
    }
}

@Composable
private fun ListedRow(
    listed: ListedFood,
    onSwap: () -> Unit,
    onAmount: () -> Unit,
    onRemove: () -> Unit,
) {
    val ingredient = listed.ingredient
    val (food, amount) = ingredient
    val called = listed.estimate?.food?.name?.takeIf { listed.isMatched && it != food.name }
    AmountRow(
        food.name,
        when {
            food.isEstimate -> stringResource(R.string.food_source_estimate)
            called != null -> stringResource(R.string.describe_called, called)
            else -> null
        },
        LocalResources.current.amount(food.id, food.base, amount),
        remember(ingredient) { amountValues(food, amount) }.values.kcal,
        onAmount,
        onRemove,
        onName = onSwap,
        extra =
            if (listed.isDoubtful) {
                { Doubt(stringResource(R.string.describe_doubtful)) }
            } else null,
    )
}
