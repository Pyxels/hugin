package de.hugin.app.ui.plan

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.selectAll
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import de.hugin.app.R
import de.hugin.app.ui.asInput
import de.hugin.app.ui.components.DecimalInput
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.StartAndEnd
import de.hugin.app.ui.components.StepButton
import de.hugin.app.ui.habits.number
import de.hugin.app.ui.theme.ChartMark
import de.hugin.app.ui.theme.Palette
import de.hugin.app.ui.theme.SeasonMark
import de.hugin.app.ui.theme.Space
import de.hugin.bridge.BridgeException
import de.hugin.bridge.PlanNumber
import de.hugin.bridge.readPlanNumber
import de.hugin.bridge.showPlanNumber
import de.hugin.bridge.stepPlanNumber

/** A number while it is typed. Until it is changed it stays the [start], not rounded as shown. */
class PlanNumberInput
private constructor(val number: PlanNumber, private var start: UInt?, text: String) {
    constructor(number: PlanNumber, start: UInt?) : this(number, start, number.input(start))

    val state = TextFieldState(text)

    val typed: String
        get() = state.text.toString()

    /** Null while the field holds no number. */
    val value: UInt?
        get() =
            try {
                read()
            } catch (_: BridgeException) {
                null
            }

    /** Why what is typed is no number, or null. */
    val problem: BridgeException?
        get() =
            try {
                read()
                null
            } catch (e: BridgeException) {
                e
            }

    private fun read(): UInt? =
        if (typed == number.input(start)) start else readPlanNumber(number, typed)

    /** An empty field steps from 0. */
    fun next(up: Boolean): UInt? = stepPlanNumber(number, value ?: 0u, up)

    fun set(value: UInt) {
        start = value
        state.setTextAndPlaceCursorAtEnd(number.input(value))
    }

    companion object {
        fun saver(number: PlanNumber): Saver<PlanNumberInput, Any> =
            listSaver(
                save = { listOf(it.start?.toInt(), it.typed) },
                restore = {
                    PlanNumberInput(number, (it[0] as Int?)?.toUInt(), it[1] as String)
                },
            )

        private fun PlanNumber.input(value: UInt?) =
            value?.let { showPlanNumber(this, it).asInput() }.orEmpty()
    }
}

@Composable
fun rememberPlanNumber(number: PlanNumber, start: UInt?): PlanNumberInput =
    rememberSaveable(saver = PlanNumberInput.saver(number)) { PlanNumberInput(number, start) }

/** The first that is typed wrong. */
fun List<PlanNumberInput>.problem(): BridgeException? = firstNotNullOfOrNull { it.problem }

/** The number to step or, with a tap on it, to type, marked when the [error] is about it. */
@Composable
fun PlanNumberField(input: PlanNumberInput, error: BridgeException?, onEdited: () -> Unit) {
    val label = stringResource(input.number.label)
    val wrong =
        when (error) {
            is BridgeException.PlanNumberInvalid -> error.number
            is BridgeException.PlanNumberOutOfRange -> error.number
            else -> null
        }
    val steps =
        @Composable { width: Modifier ->
            Step(input, onEdited, up = false, stringResource(R.string.step_less, label))
            TypedNumber(input, label, isError = wrong == input.number, onEdited, width)
            Step(input, onEdited, up = true, stringResource(R.string.step_more, label))
        }
    if (isLargeFont()) {
        Column(Modifier.fillMaxWidth()) {
            Label(label)
            Row { steps(Modifier.weight(1f)) }
        }
    } else {
        StartAndEnd(
            Modifier.fillMaxWidth(),
            end = { steps(Modifier.width(SeasonMark.number)) },
        ) {
            Label(label)
        }
    }
}

/** 50 min, as wide as the largest number. */
@Composable
private fun TypedNumber(
    input: PlanNumberInput,
    label: String,
    isError: Boolean,
    onEdited: () -> Unit,
    modifier: Modifier,
) {
    val color = if (isError) Palette.error else Palette.text
    val style = MaterialTheme.typography.titleMedium.copy(color = color)
    val interactions = remember { MutableInteractionSource() }
    val isFocused by interactions.collectIsFocusedAsState()
    // Typing replaces the number.
    LaunchedEffect(isFocused) { if (isFocused) input.state.edit { selectAll() } }
    LaunchedEffect(interactions, input) {
        interactions.interactions.collect {
            if (it is PressInteraction.Release) input.state.edit { selectAll() }
        }
    }
    BasicTextField(
        input.state,
        modifier.heightIn(min = Space.touchTarget).wrapContentHeight().semantics {
            contentDescription = label
        },
        interactionSource = interactions,
        inputTransformation = {
            if (DecimalInput.matches(asCharSequence())) onEdited() else revertAllChanges()
        },
        textStyle = style.copy(textAlign = TextAlign.End),
        keyboardOptions =
            KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Done),
        lineLimits = TextFieldLineLimits.SingleLine,
        cursorBrush = SolidColor(Palette.accent),
        decorator = { field ->
            Column(verticalArrangement = Arrangement.spacedBy(ChartMark.line)) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(ChartMark.dotGap),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                        if (input.typed.isEmpty())
                            Text("\u2212", color = Palette.muted, style = style)
                        field()
                    }
                    Text(
                        stringResource(input.number.unit),
                        Modifier.weight(1f),
                        color = if (input.typed.isEmpty()) Palette.muted else color,
                        maxLines = 1,
                        softWrap = false,
                        style = style,
                    )
                }
                HorizontalDivider(
                    color =
                        when {
                            isError -> Palette.error
                            isFocused -> Palette.accent
                            else -> Palette.outline
                        }
                )
            }
        },
    )
}

@Composable
private fun Step(input: PlanNumberInput, onEdited: () -> Unit, up: Boolean, description: String) {
    StepButton(
        if (up) R.drawable.ic_plus else R.drawable.ic_minus,
        description,
        enabled = input.next(up) != null,
        onStep = {
            input.next(up)?.let(input::set)
            onEdited()
        },
    )
}
