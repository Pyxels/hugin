package de.hugin.app

import android.app.AlarmManager
import android.app.PendingIntent
import android.os.Build

/** Runs [alarm] at the instant [at], in UTC milliseconds, also while the phone sleeps. */
fun AlarmManager.setOnTime(at: Long, alarm: PendingIntent) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || canScheduleExactAlarms()) {
        setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, alarm)
    } else {
        // Only on Android 12, where it can be taken away: then minutes late.
        setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, alarm)
    }
}
