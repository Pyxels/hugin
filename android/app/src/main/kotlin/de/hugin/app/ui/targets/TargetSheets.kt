package de.hugin.app.ui.targets

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.Core
import de.hugin.app.R
import de.hugin.app.query
import de.hugin.app.ui.components.About
import de.hugin.app.ui.components.Appearing
import de.hugin.app.ui.components.BigNumberField
import de.hugin.app.ui.components.Caption
import de.hugin.app.ui.components.ErrorText
import de.hugin.app.ui.components.HuginSheet
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.Segments
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.StepButton
import de.hugin.app.ui.components.TwoButtons
import de.hugin.app.ui.components.WeekdayPicker
import de.hugin.app.ui.components.asFooter
import de.hugin.app.ui.components.rememberSheetWriter
import de.hugin.app.ui.components.selected
import de.hugin.app.ui.short
import de.hugin.app.ui.text
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.GoalPreview
import de.hugin.bridge.TargetChoice
import de.hugin.bridge.TargetGoal
import de.hugin.bridge.TargetLimit
import de.hugin.bridge.TargetNumber
import de.hugin.bridge.TargetOutlook
import de.hugin.bridge.aimTarget
import de.hugin.bridge.stepTarget
import de.hugin.bridge.toggleHigherDay
import java.time.DayOfWeek
import java.time.LocalDate
import kotlin.math.roundToInt

private val ChoiceSaver =
    listSaver<TargetChoice, Any>(
        save = {
            listOf(
                it.goal,
                it.weeklyPercent,
                it.floor.toInt(),
                it.proteinPerKg,
                it.fatPercent.toInt(),
                ArrayList(it.higherDays),
                it.higherPercent.toInt(),
            )
        },
        restore = { saved ->
            TargetChoice(
                goal = saved[0] as TargetGoal,
                weeklyPercent = saved[1] as Double,
                floor = (saved[2] as Int).toUInt(),
                proteinPerKg = saved[3] as Double,
                fatPercent = (saved[4] as Int).toUInt(),
                higherDays = (saved[5] as List<*>).map { it as DayOfWeek },
                higherPercent = (saved[6] as Int).toUInt(),
            )
        },
    )

/** To lose, hold or gain, and how fast. */
@Composable
fun GoalSheet(core: Core, choice: TargetChoice, today: LocalDate, onClose: () -> Unit) {
    ChoiceSheet(
        core,
        R.string.target_goal,
        choice,
        today,
        onClose,
        fields = { draft, outlook, onChange ->
            Segments(
                TargetGoal.entries,
                draft.goal,
                label = { stringResource(it.label) },
                onPick = { if (it != draft.goal) onChange(aimTarget(draft, it)) },
                ground = Palette.ground,
            )
            Stepper(
                R.string.target_rate,
                // Without what the first goal needs there is no weight.
                outlook?.let { goalText(draft.goal, it.goalKg, isExact = true) },
                draft,
                TargetNumber.WEEKLY_PERCENT,
                onChange,
                about =
                    if (draft.goal == TargetGoal.HOLD) null
                    else percentOfWeight(draft.weeklyPercent),
                hasLabel = false,
            )
        },
        result = { draft, preview ->
            Differences(draft, preview)
            LimitRoom(preview.outlook)
        },
    )
}

/** What no target goes below. */
@Composable
fun FloorSheet(core: Core, choice: TargetChoice, today: LocalDate, onClose: () -> Unit) {
    ChoiceSheet(
        core,
        R.string.target_floor,
        choice,
        today,
        onClose,
        fields = { draft, _, onChange ->
            About(stringResource(R.string.target_floor_about))
            Stepper(
                R.string.target_floor,
                stringResource(R.string.food_kcal, draft.floor.toDouble()),
                draft,
                TargetNumber.FLOOR,
                onChange,
                hasLabel = false,
            )
        },
        result = { draft, preview ->
            Differences(draft, preview)
            LimitRoom(preview.outlook)
        },
    )
}

/** What the target would be, and how much more or less than now. */
@Composable
private fun Differences(draft: TargetChoice, preview: GoalPreview) {
    val outlook = preview.outlook
    val change = preview.change
    Column {
        Difference(
            stringResource(draft.dailyLabel),
            stringResource(R.string.food_kcal, outlook.kcal.toDouble()),
            change?.kcal,
        )
        Difference(
            stringResource(R.string.food_protein),
            stringResource(R.string.food_grams_whole, outlook.protein.toDouble()),
            change?.protein,
        )
        Difference(
            stringResource(R.string.food_carbs),
            stringResource(R.string.food_grams_whole, outlook.carbs.toDouble()),
            change?.carbs,
        )
        Difference(
            stringResource(R.string.food_fat),
            stringResource(R.string.food_grams_whole, outlook.fat.toDouble()),
            change?.fat,
        )
    }
}

/** Calorie target 2,200 kcal, 90 more */
@Composable
private fun Difference(name: String, value: String, change: Int?) {
    HorizontalDivider(color = Palette.track)
    StartAndEnd(
        Modifier.fillMaxWidth().padding(vertical = Space.gap).semantics(mergeDescendants = true) {},
        end = {
            Text(value, style = MaterialTheme.typography.labelLarge)
            change?.let {
                Caption(
                    changeText(it),
                    Modifier.padding(start = Space.tight).widthIn(min = ChartMark.valueWidth),
                    TextAlign.End,
                )
            }
        },
    ) {
        Label(name)
    }
}

/** Why the target does not lead to the goal. Its room is always there: nothing else may move. */
@Composable
private fun LimitRoom(outlook: TargetOutlook) {
    Box {
        TargetLimit.entries.forEach { limit ->
            Column(
                Modifier.alpha(0f).clearAndSetSemantics {},
                verticalArrangement = Arrangement.spacedBy(Space.tight),
            ) {
                About(stringResource(R.string.target_off_goal_less, "0.00"))
                About(stringResource(limit.text))
            }
        }
        if (outlook.isOffGoal) OffGoal(outlook, isExact = true)
    }
}

/** How much protein and fat. */
@Composable
fun MacrosSheet(core: Core, choice: TargetChoice, today: LocalDate, onClose: () -> Unit) {
    ChoiceSheet(
        core,
        R.string.target_macros,
        choice,
        today,
        onClose,
        fields = { draft, _, onChange ->
            About(stringResource(R.string.target_macros_about))
            Stepper(
                R.string.target_protein,
                stringResource(R.string.target_protein_value, draft.proteinPerKg.short()),
                draft,
                TargetNumber.PROTEIN_PER_KG,
                onChange,
            )
            Stepper(
                R.string.target_fat,
                stringResource(R.string.target_percent, draft.fatPercent.toString()),
                draft,
                TargetNumber.FAT_PERCENT,
                onChange,
            )
            About(stringResource(R.string.target_carbs_rest))
        },
        result = { _, preview -> Macros(preview.outlook) },
    )
}

/** Which days get more, and how much. */
@Composable
fun HigherDaysSheet(core: Core, choice: TargetChoice, today: LocalDate, onClose: () -> Unit) {
    ChoiceSheet(
        core,
        R.string.target_higher,
        choice,
        today,
        onClose,
        fields = { draft, _, onChange ->
            About(stringResource(R.string.target_higher_about))
            Column {
                WeekdayPicker(
                    draft.higherDays,
                    onToggle = { day -> toggleHigherDay(draft, day)?.let(onChange) },
                    isEnabled = { toggleHigherDay(draft, it) != null },
                )
                Appearing(draft.takeIf { it.higherDays.isNotEmpty() }, above = Space.gap) {
                    Stepper(
                        R.string.target_higher_percent,
                        stringResource(R.string.target_percent, it.higherPercent.toString()),
                        it,
                        TargetNumber.HIGHER_PERCENT,
                        onChange,
                    )
                }
            }
        },
        result = { _, preview ->
            val outlook = preview.outlook
            outlook.higherLimitText()?.let { About(it) }
            WeekBars(outlook)
            HigherAndOthers(outlook)
        },
    )
}

/** What the choice of a sheet would lead to, or why it cannot be made. */
private class Preview(val result: GoalPreview?, val problem: BridgeException?)

/** Changes a draft of the [choice] with [fields], shows what it leads to and saves it. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ChoiceSheet(
    core: Core,
    @StringRes title: Int,
    choice: TargetChoice,
    today: LocalDate,
    onClose: () -> Unit,
    fields: @Composable (TargetChoice, TargetOutlook?, onChange: (TargetChoice) -> Unit) -> Unit,
    result: @Composable (TargetChoice, GoalPreview) -> Unit,
) {
    var draft by rememberSaveable(stateSaver = ChoiceSaver) { mutableStateOf(choice) }
    val writer = rememberSheetWriter(core, onClose)
    val preview =
        core
            .query(draft, today) { hugin ->
                try {
                    Preview(hugin.goalPreview(draft, today), null)
                } catch (e: BridgeException.TargetWithoutWeight) {
                    Preview(null, e)
                } catch (e: BridgeException.TargetWithoutExpenditure) {
                    Preview(null, e)
                }
            }
            ?.value ?: return
    HuginSheet(
        onClose,
        writer.state,
        footer = {
            val saved = draft
            TwoButtons(
                stringResource(R.string.cancel),
                onNo = onClose,
                stringResource(R.string.save),
                onYes = { writer.writeAndClose { it.chooseTarget(saved, today) } },
                Modifier.asFooter(),
                canAccept = preview.result != null,
            )
        },
    ) {
        SheetTitle(title)
        fields(draft, preview.result?.outlook) {
            // What is saved stays in the sheet while it closes.
            if (!writer.isWriting) {
                draft = it
                writer.error = null
            }
        }
        preview.result?.let { result(draft, it) }
        (writer.error ?: preview.problem)?.let {
            ErrorText(it.text(), Modifier.fillMaxWidth(), TextAlign.Center)
        }
    }
}

/** Up to four digits, while typing. */
private val KcalInput = Regex("""\d{0,4}""")

/** The expenditure, typed by hand; [kcal] is the one there is. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExpenditureSheet(
    core: Core,
    kcal: Double?,
    isStart: Boolean,
    today: LocalDate,
    onClose: () -> Unit,
) {
    val initial = rememberSaveable { kcal?.roundToInt()?.toString().orEmpty() }
    val isFirst = rememberSaveable { isStart }
    var input by
        rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(selected(initial)) }
    val writer = rememberSheetWriter(core, onClose)
    // The number there is stays as it is, not rounded as shown.
    val typed = input.text.takeIf { it != initial }?.toDoubleOrNull()
    fun save() {
        if (typed != null) writer.writeAndClose { it.setExpenditure(typed, today) }
    }
    HuginSheet(onClose, writer.state) {
        SheetTitle(R.string.targets_burned)
        BigNumberField(
            writer.state,
            input,
            KcalInput,
            stringResource(R.string.food_kcal_unit),
            isError = writer.error != null,
            onChange = {
                if (it.text != input.text) writer.error = null
                input = it
            },
            onDone = ::save,
            Modifier.fillMaxWidth(),
        )
        writer.error?.let { ErrorText(it.text(), Modifier.fillMaxWidth(), TextAlign.Center) }
        About(
            stringResource(
                if (isFirst) R.string.expenditure_about_start else R.string.expenditure_about
            )
        )
        SaveButton(enabled = typed != null, ::save)
    }
}

@Composable
private fun SheetTitle(@StringRes text: Int) {
    Text(
        stringResource(text),
        Modifier.semantics { heading() },
        style = MaterialTheme.typography.titleLarge,
    )
}

@Composable
private fun SaveButton(enabled: Boolean, onClick: () -> Unit) {
    Button(
        onClick,
        Modifier.fillMaxWidth().heightIn(min = Space.touchTarget),
        enabled = enabled,
    ) {
        Text(stringResource(R.string.save))
    }
}

/** A [number] of the [draft] with its [value] as shown, and buttons that step it in its range. */
@Composable
private fun Stepper(
    @StringRes name: Int,
    value: String?,
    draft: TargetChoice,
    number: TargetNumber,
    onChange: (TargetChoice) -> Unit,
    about: String? = null,
    hasLabel: Boolean = true,
) {
    val label = stringResource(name)
    val less = stepTarget(draft, number, false)
    val more = stepTarget(draft, number, true)
    if (hasLabel) Label(label)
    Row(verticalAlignment = Alignment.CenterVertically) {
        StepButton(
            R.drawable.ic_minus,
            stringResource(R.string.step_less, label),
            enabled = less != null,
            onStep = { less?.let(onChange) },
        )
        Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
            value?.let {
                Text(
                    it,
                    textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.headlineSmall,
                )
            }
            about?.let { Caption(it) }
        }
        StepButton(
            R.drawable.ic_plus,
            stringResource(R.string.step_more, label),
            enabled = more != null,
            onStep = { more?.let(onChange) },
        )
    }
}
