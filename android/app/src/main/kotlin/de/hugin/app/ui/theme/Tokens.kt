package de.hugin.app.ui.theme

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.tween
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

// Mirrors docs/design/tokens.json; change both together.

object Palette {
    val ground = Color(0xFFEEF2EF)
    val surface = Color(0xFFFFFFFF)
    val text = Color(0xFF17211D)
    val muted = Color(0xFF55635C)
    val track = Color(0xFFE3EAE6)
    val outline = Color(0xFF6F7C75)
    val accent = Color(0xFF0F766E)
    val accentSoft = Color(0xFF87BBB7)
    val onAccent = Color(0xFFFFFFFF)
    val error = Color(0xFFB3261E)
    val protein = Color(0xFF00B894)
    val carbs = Color(0xFFF47230)
    val fat = Color(0xFF257DE0)

    /** What is on the plate, and what of it is beyond the target. For kcal it is [accentSoft]. */
    val proteinSoft = Color(0xFF99E3D4)
    val carbsSoft = Color(0xFFFBC7AC)
    val fatSoft = Color(0xFFA8CBF3)
    val overSoft = Color(0xFFB7C1BC)
    val sleepDeep = Color(0xFF1F55AE)
    val sleepLight = Color(0xFF5A9BEA)
    val sleepRem = Color(0xFFA9CBF7)
    val sleepAwake = Color(0xFFD5DCD8)
    val effortEasy = Color(0xFFA48BE0)
    val effortMedium = Color(0xFF7650C4)
    val effortHard = Color(0xFF43238C)
    val otherSport = Color(0xFFD5DCD8)
    val movedGround = Color(0xFFCFE3E1)
    val signalGreen = Color(0xFF1E8E5A)
    val signalAmber = Color(0xFFBF7E00)
    val signalRed = Color(0xFFC8372D)

    /** What is drawn on the picture of a feedback report, and nothing else. */
    val ink = Color(0xFFE6007E)

    /** From 1 to 5. */
    val ratings =
        listOf(
            Color(0xFFDB8760),
            Color(0xFFF0CBB4),
            Color(0xFFD5DCD8),
            Color(0xFFA5D3C9),
            Color(0xFF45A899),
        )
}

object Space {
    val screen = 16.dp
    val card = 18.dp
    val gap = 10.dp
    val tight = 6.dp
    val touchTarget = 48.dp
    val addButton = 56.dp
    val lift = 1.dp
    val border = 1.dp
}

object IconSize {
    val inline = 12.dp
    val small = 16.dp
    val large = 22.dp
    val circleSmall = 24.dp
    val circle = 28.dp
    val mark = 34.dp
}

object Radius {
    val card = 24.dp
    val tile = 20.dp
    val barEnd = 4.dp
}

object CameraView {
    val height = 240.dp
    val frameLine = 2.dp
    const val FRAME_SHARE = 0.8f

    /** All that the sensor sees, held upright. */
    const val PHOTO_ASPECT = 3f / 4f
}

object CheckInMark {
    val face = 52.dp
    val answer = 60.dp
    val body = 216.dp
}

object ReportPicture {
    val small = 72.dp
    val sheet = 240.dp
    val page = 420.dp

    /** How wide the ink is, as a part of the shorter side. */
    const val INK_SHARE = 0.012f
}

object ChartMark {
    val barSmall = 4.dp
    val barSmallWidth = 56.dp
    val bar = 6.dp
    val barLarge = 10.dp
    val line = 2.dp
    val marker = 8.dp
    val dayMarkLine = 1.5.dp
    val dot = 4.dp
    val dotGap = 4.dp
    val streakWidth = 40.dp
    val numberWidth = 72.dp
    val segmentGap = 2.dp
    val grid = 1.dp
    val sparkline = 30.dp
    val sparklineSmall = 18.dp
    val nightWidth = 16.dp
    val plot = 180.dp
    val row = 76.dp
    val scale = 32.dp
    val needs = 56.dp
    val weekLine = 64.dp
    val weekLabel = 58.dp
    val weeks = 290.dp
    val outside = 8.dp
    val latest = 11.dp
    val cross = 8.dp
    val gauge = 10.dp
    val gaugeLine = 3.dp
    val gaugeWidth = 84.dp
    val nameWidth = 96.dp
    val valueWidth = 64.dp
    val loads = 100.dp
    val nights = 130.dp
    val ring = 36.dp
    val ringLine = 4.dp
    val ringLarge = 116.dp
    val week = 64.dp
    val weekWidth = 24.dp
    const val FILL_ALPHA = 0.1f
    const val DOT_ALPHA = 0.5f
}

/** A week as seven columns: large, tall for before and after, and small on a card or in a month. */
object WeekMark {
    val column = 30.dp
    val height = 98.dp
    val above = 34.dp
    val below = 40.dp
    val corner = 6.dp
    val cap = 8.dp
    val iconFrom = 17.dp
    val icon = 16.dp
    val rest = 4.dp
    val ring = 3.dp
    val dash = 4.dp
    val dashGap = 3.dp
    val stripe = 8.dp
    val tall = 200.dp
    val cardColumn = 12.dp
    val cardHeight = 44.dp
    val cardCorner = 3.dp
    val cardCap = 4.dp
    val monthColumn = 12.dp
    val monthHeight = 28.dp
}

object SeasonMark {
    val bar = 6.dp
    val height = 54.dp
    val flag = 17.dp
    val row = 40.dp
    val date = 52.dp
    val event = 52.dp
    val tab = 76.dp
    val circle = 40.dp
    val raceCircle = 64.dp
    val number = 108.dp
}

/** How everything moves: at most 300 ms after a tap, and never past its end. */
object Motion {
    /** An answer shows this long before the next question comes. */
    const val MARK = 100

    private const val QUICK = 120
    private const val CHANGE = 200
    private val Curve = CubicBezierEasing(0.2f, 0f, 0f, 1f)

    /** For what fades. */
    fun <T> quick(delay: Int = 0): FiniteAnimationSpec<T> = tween(QUICK, delay, Curve)

    /** For what moves or grows. */
    fun <T> change(delay: Int = 0): FiniteAnimationSpec<T> = tween(CHANGE, delay, Curve)
}
