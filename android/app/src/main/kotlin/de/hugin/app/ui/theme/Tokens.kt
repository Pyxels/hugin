package de.hugin.app.ui.theme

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
    val onAccent = Color(0xFFFFFFFF)
    val protein = Color(0xFF00B894)
    val carbs = Color(0xFFF47230)
    val fat = Color(0xFF257DE0)
    val sleepDeep = Color(0xFF1F55AE)
    val sleepLight = Color(0xFF5A9BEA)
    val sleepRem = Color(0xFFA9CBF7)
    val sleepAwake = Color(0xFFD5DCD8)
}

object Space {
    val screen = 16.dp
    val card = 18.dp
    val gap = 10.dp
    val touchTarget = 48.dp
}

object Radius {
    val card = 24.dp
    val tile = 20.dp
    val barEnd = 4.dp
}

object ChartMark {
    val bar = 6.dp
    val barLarge = 10.dp
    val line = 2.dp
    val marker = 8.dp
    val segmentGap = 2.dp
}
