package de.hugin.app.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import de.hugin.app.R
import de.hugin.app.ui.asInput
import de.hugin.app.ui.components.DecimalField
import de.hugin.app.ui.components.Label
import de.hugin.app.ui.components.SheetWriter
import de.hugin.app.ui.components.StepButton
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

    var typed by mutableStateOf(text)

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
        typed = number.input(value)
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

/** The number to type or to step, marked when the [writer] was refused because of it. */
@Composable
fun PlanNumberField(input: PlanNumberInput, writer: SheetWriter) {
    val label = stringResource(input.number.label)
    val wrong =
        when (val error = writer.error) {
            is BridgeException.PlanNumberInvalid -> error.number
            is BridgeException.PlanNumberOutOfRange -> error.number
            else -> null
        }
    Column(verticalArrangement = Arrangement.spacedBy(Space.tight)) {
        Label(label)
        Row(
            horizontalArrangement = Arrangement.spacedBy(Space.gap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Step(input, writer, up = false, stringResource(R.string.step_less, label))
            DecimalField(
                input.typed,
                label = null,
                stringResource(input.number.unit),
                onChange = {
                    input.typed = it
                    writer.error = null
                },
                Modifier.weight(1f).semantics { contentDescription = label },
                isError = wrong == input.number,
                imeAction = ImeAction.Done,
            )
            Step(input, writer, up = true, stringResource(R.string.step_more, label))
        }
    }
}

@Composable
private fun Step(input: PlanNumberInput, writer: SheetWriter, up: Boolean, description: String) {
    StepButton(
        if (up) R.drawable.ic_plus else R.drawable.ic_minus,
        description,
        enabled = input.next(up) != null,
        onStep = {
            input.next(up)?.let(input::set)
            writer.error = null
        },
    )
}
