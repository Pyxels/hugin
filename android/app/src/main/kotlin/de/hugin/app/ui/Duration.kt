package de.hugin.app.ui

import android.content.res.Resources
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalResources
import de.hugin.app.R

/** 7 h 05, or 25 min */
fun Resources.duration(minutes: UInt): String {
    val total = minutes.toInt()
    return if (total < 60) getString(R.string.duration_minutes, total)
    else getString(R.string.duration_hours, total / 60, total % 60)
}

@Composable fun duration(minutes: UInt): String = LocalResources.current.duration(minutes)
