package de.hugin.app.ui.checkins

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import de.hugin.app.R
import de.hugin.app.ui.theme.Palette
import de.hugin.bridge.CheckInPain
import de.hugin.bridge.CheckInPart
import de.hugin.bridge.CheckInStep
import java.io.Serializable
import java.time.LocalDate

/**
 * The check-in in the sheet and the [step] it shows, null while the core decides where it goes on:
 * with a [rating], given on the card, after saving that. The day stays when a new one begins.
 */
data class CheckInOnDay(
    val day: LocalDate,
    val part: CheckInPart,
    val step: CheckInStep? = null,
    val rating: Int? = null,
) : Serializable

@get:DrawableRes
val CheckInPart.icon: Int
    get() =
        when (this) {
            CheckInPart.MORNING -> R.drawable.ic_sunrise
            CheckInPart.EVENING -> R.drawable.ic_moon
        }

@get:StringRes
val CheckInPart.title: Int
    get() =
        when (this) {
            CheckInPart.MORNING -> R.string.check_in_morning
            CheckInPart.EVENING -> R.string.check_in_evening
        }

/** The first one. */
@get:StringRes
val CheckInPart.question: Int
    get() =
        when (this) {
            CheckInPart.MORNING -> R.string.check_in_feeling
            CheckInPart.EVENING -> R.string.check_in_day
        }

@StringRes
fun CheckInStep.question(part: CheckInPart, isToday: Boolean): Int =
    when (this) {
        CheckInStep.RATING -> part.question
        CheckInStep.PAIN -> R.string.check_in_pain
        CheckInStep.PLACE -> R.string.check_in_place
        CheckInStep.WEIGHT -> R.string.check_in_weight
        CheckInStep.AVOID -> if (isToday) R.string.check_in_avoid else R.string.check_in_avoid_past
        CheckInStep.NOTES -> R.string.check_in_tags
        CheckInStep.OPEN -> R.string.check_in_open
        CheckInStep.RESULT -> R.string.check_in_result
    }

@get:StringRes
val CheckInPain.answer: Int
    get() =
        when (this) {
            CheckInPain.NONE -> R.string.pain_none
            CheckInPain.MINOR -> R.string.pain_minor
            CheckInPain.NOTICEABLE -> R.string.pain_noticeable
        }

@get:StringRes
val CheckInPain.label: Int
    get() =
        when (this) {
            CheckInPain.NONE -> R.string.pain_no_pain
            CheckInPain.MINOR -> R.string.pain_minor_pain
            CheckInPain.NOTICEABLE -> R.string.pain_noticeable_pain
        }

/** The words for 1 to 5. */
val RatingWords =
    listOf(
        R.string.rating_1,
        R.string.rating_2,
        R.string.rating_3,
        R.string.rating_4,
        R.string.rating_5,
    )

private const val EYE = 0.055f
private const val LINE = 0.06f
private const val MIDDLE = 3

/** The face of a [rating] from 1 to 5: the better, the more it smiles. */
@Composable
fun RatingFace(rating: Int, size: Dp) {
    Canvas(Modifier.size(size)) { ratingFace(rating) }
}

/** The same in the middle of a drawing. */
fun DrawScope.ratingFace(rating: Int) {
    val side = size.minDimension
    fun at(x: Float, y: Float) = center + Offset(side * (x - 0.5f), side * (y - 0.5f))
    drawCircle(Palette.ratings[rating - 1])
    drawCircle(Palette.text, side * EYE, at(0.36f, 0.4f))
    drawCircle(Palette.text, side * EYE, at(0.64f, 0.4f))
    val bend = (rating - MIDDLE) * 0.065f
    val corner = 0.66f - bend * 0.6f
    val left = at(0.31f, corner)
    val control = at(0.5f, corner + 2 * bend)
    val right = at(0.69f, corner)
    val mouth =
        Path().apply {
            moveTo(left.x, left.y)
            quadraticTo(control.x, control.y, right.x, right.y)
        }
    drawPath(mouth, Palette.text, style = Stroke(side * LINE, cap = StrokeCap.Round))
}
