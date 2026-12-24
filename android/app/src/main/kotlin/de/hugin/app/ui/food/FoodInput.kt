package de.hugin.app.ui.food

import de.hugin.app.ui.asInput
import de.hugin.bridge.Food
import de.hugin.bridge.FoodBase
import de.hugin.bridge.FoodDraft
import de.hugin.bridge.FoodLabel
import de.hugin.bridge.FoodPrefill
import de.hugin.bridge.FoodValues
import de.hugin.bridge.LabelExtras
import de.hugin.bridge.isLabelDoubtful
import java.io.Serializable

/** The fields of the own-food form as they are typed. */
data class FoodInput(
    val name: String = "",
    val base: FoodBase = FoodBase.GRAM,
    val kcal: String = "",
    val protein: String = "",
    val carbs: String = "",
    val fat: String = "",
    val fibre: String = "",
    val sugar: String = "",
    val salt: String = "",
    /** Only of a label. */
    val serving: String = "",
) : Serializable {
    constructor(
        food: Food
    ) : this(
        food.name,
        food.base,
        food.values.kcal.input(),
        food.values.protein.input(),
        food.values.carbs.input(),
        food.values.fat.input(),
        food.values.fibre.input(),
        food.values.sugar.input(),
        food.values.salt.input(),
    )

    constructor(
        start: ProductStart
    ) : this(
        start.name.orEmpty(),
        start.base,
        start.kcal.input(),
        start.protein.input(),
        start.carbs.input(),
        start.fat.input(),
        start.fibre.input(),
        start.sugar.input(),
        start.salt.input(),
    )

    /** Null while one that is needed is missing. */
    fun draft(): FoodDraft? {
        val values =
            FoodValues(
                kcal = kcal.toDoubleOrNull() ?: return null,
                protein = protein.toDoubleOrNull() ?: return null,
                carbs = carbs.toDoubleOrNull() ?: return null,
                fat = fat.toDoubleOrNull() ?: return null,
                fibre = fibre.toDoubleOrNull(),
                sugar = sugar.toDoubleOrNull(),
                salt = salt.toDoubleOrNull(),
            )
        return FoodDraft(name, base, values)
    }

    /**
     * This with what [label] holds, except for what the user typed, which is what differs from
     * [untouched]. What the label does not say is empty then, never left over from another one.
     */
    fun filledWith(label: FoodInput, untouched: FoodInput): FoodInput {
        fun fill(field: (FoodInput) -> String): String {
            val isTyped = field(this).isNotEmpty() && field(this) != field(untouched)
            return if (isTyped) field(this) else field(label)
        }
        return FoodInput(
            fill(FoodInput::name),
            label.base,
            fill(FoodInput::kcal),
            fill(FoodInput::protein),
            fill(FoodInput::carbs),
            fill(FoodInput::fat),
            fill(FoodInput::fibre),
            fill(FoodInput::sugar),
            fill(FoodInput::salt),
            fill(FoodInput::serving),
        )
    }

    /** Whether the user typed values that are for something else than those of [label]. */
    fun contradicts(label: FoodInput, untouched: FoodInput): Boolean {
        if (base == label.base) return false
        val filled = filledWith(label, untouched)
        return base != untouched.base || filled != label.copy(name = filled.name)
    }
}

/** What Claude read on a label, for as long as the form is open. */
data class ReadLabel(
    /** What it fills in. Empty is what it could not read. */
    val input: FoodInput,
    /** The name of the portion that the serving becomes. */
    val servingName: String?,
    val hasAlcohol: Boolean,
    val hasPolyols: Boolean,
    val cost: Double,
) : Serializable {
    constructor(
        label: FoodLabel
    ) : this(
        label.prefill.input().copy(serving = label.serving?.size.input()),
        label.serving?.name,
        label.extras.hasAlcohol,
        label.extras.hasPolyols,
        label.cost,
    )

    /** Whether the kcal and macros in the form clearly contradict each other. */
    fun isDoubtful(input: FoodInput): Boolean =
        isLabelDoubtful(
            FoodPrefill(
                input.name,
                input.base,
                input.kcal.toDoubleOrNull(),
                input.protein.toDoubleOrNull(),
                input.carbs.toDoubleOrNull(),
                input.fat.toDoubleOrNull(),
                input.fibre.toDoubleOrNull(),
                input.sugar.toDoubleOrNull(),
                input.salt.toDoubleOrNull(),
            ),
            LabelExtras(hasAlcohol, hasPolyols),
        )
}

private fun FoodPrefill.input() =
    FoodInput(
        name.orEmpty(),
        base,
        kcal.input(),
        protein.input(),
        carbs.input(),
        fat.input(),
        fibre.input(),
        sugar.input(),
        salt.input(),
    )

private fun Double?.input() = this?.asInput().orEmpty()
