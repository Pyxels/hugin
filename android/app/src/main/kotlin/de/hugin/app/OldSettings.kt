package de.hugin.app

import android.content.Context
import de.hugin.bridge.ClaudeModel
import de.hugin.bridge.ReminderSettings
import de.hugin.bridge.Settings
import de.hugin.bridge.defaultSettings
import java.time.LocalTime

/** The settings of an installation from before the core kept them, else the defaults. */
fun Context.oldSettings(): Settings {
    val default = defaultSettings()
    val settings = getSharedPreferences("settings", Context.MODE_PRIVATE)
    val reminders = getSharedPreferences("reminders", Context.MODE_PRIVATE)
    fun time(key: String) = reminders.getString(key, null)?.let(LocalTime::parse)
    val model = settings.getString("claude.model", null)
    return Settings(
        reminders =
            with(default.reminders) {
                ReminderSettings(
                    reminders.getBoolean("morning_on", isMorningOn),
                    reminders.getInt("morning_minutes", minutes.toInt()).toUInt(),
                    time("morning_fixed") ?: morningTime,
                    reminders.getBoolean("evening_on", isEveningOn),
                    time("evening_fixed") ?: eveningTime,
                )
            },
        syncInterval =
            when (settings.getString("garmin.interval", null)) {
                "Off" -> 0u
                "OneHour" -> 1u
                "ThreeHours" -> 3u
                "SixHours" -> 6u
                "TwelveHours" -> 12u
                else -> default.syncInterval
            },
        claudeModel = ClaudeModel.entries.find { it.name == model } ?: default.claudeModel,
    )
}
