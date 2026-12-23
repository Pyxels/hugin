package de.hugin.app.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import de.hugin.app.R

/** One variable font file: without the `wght` setting every weight draws its thinnest instance. */
private fun manrope(weight: FontWeight) =
    Font(
        R.font.manrope,
        weight,
        variationSettings = FontVariation.Settings(FontVariation.weight(weight.weight)),
    )

private val Manrope =
    FontFamily(
        manrope(FontWeight.Normal),
        manrope(FontWeight.SemiBold),
        manrope(FontWeight.Bold),
        manrope(FontWeight.ExtraBold),
    )

private fun style(size: Int, weight: FontWeight, tracking: Double = 0.0) =
    TextStyle(
        fontFamily = Manrope,
        fontWeight = weight,
        fontSize = size.sp,
        letterSpacing = tracking.em,
    )

private val Base = Typography()

/** The token named in the comment fills the Material slot; the other slots only change font. */
val HuginTypography =
    Typography(
        displayLarge = Base.displayLarge.copy(fontFamily = Manrope),
        displayMedium = Base.displayMedium.copy(fontFamily = Manrope),
        displaySmall = style(30, FontWeight.ExtraBold, -0.02), // display
        headlineLarge = Base.headlineLarge.copy(fontFamily = Manrope),
        headlineMedium = style(26, FontWeight.ExtraBold, -0.02), // title
        headlineSmall = style(24, FontWeight.ExtraBold, -0.01), // number
        titleLarge = style(20, FontWeight.ExtraBold, -0.01), // subtitle
        titleMedium = style(15, FontWeight.ExtraBold), // heading
        titleSmall = Base.titleSmall.copy(fontFamily = Manrope),
        bodyLarge = style(15, FontWeight.SemiBold), // body
        bodyMedium = style(13, FontWeight.SemiBold), // label
        bodySmall = style(12, FontWeight.Normal), // caption
        labelLarge = style(13, FontWeight.Bold), // value
        labelMedium = Base.labelMedium.copy(fontFamily = Manrope),
        labelSmall = Base.labelSmall.copy(fontFamily = Manrope),
    )
