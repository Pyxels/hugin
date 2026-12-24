package de.hugin.app

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.os.Bundle
import androidx.compose.ui.graphics.toArgb
import androidx.core.content.edit
import de.hugin.app.ui.checkins.icon
import de.hugin.app.ui.checkins.question
import de.hugin.app.ui.checkins.title
import de.hugin.app.ui.theme.Palette
import de.hugin.bridge.BridgeException
import de.hugin.bridge.CheckInPart
import de.hugin.bridge.PhoneAlarms
import de.hugin.bridge.PhoneTime
import de.hugin.bridge.Reminder
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

private const val CHANNEL = "check_ins"
private const val DAY = "day"

/** A check-in writes with every answer; the alarms wait until it pauses. */
private const val SETTLE_MILLIS = 300L

private const val ALARM_RANG = "alarm_rang"
private const val ALARM_DROPPED = "alarm_dropped"
private const val ALARM_NEXT = "alarm_next"
private const val ALARM_NEXT_LOCAL = "alarm_next_local"

/**
 * Reminds of the check-ins. The core says when, from its settings and the phone's alarm clock;
 * Android keeps the alarms, so nothing of the app has to run meanwhile.
 */
class CheckInReminders(private val context: Context, private val core: Core) {
    private val scope = MainScope()
    private val alarms = context.getSystemService(AlarmManager::class.java)
    private val notifications = context.getSystemService(NotificationManager::class.java)
    private val stored by lazy { context.getSharedPreferences("reminders", Context.MODE_PRIVATE) }

    /** Held while setting the alarms, so that an older state never replaces a newer one. */
    private val updating = Mutex()

    init {
        val name = context.getString(R.string.check_in_channel)
        val channel = NotificationChannel(CHANNEL, name, NotificationManager.IMPORTANCE_DEFAULT)
        channel.setShowBadge(false)
        notifications.createNotificationChannel(channel)
        // Any write can finish, dismiss or delete a check-in, or change the settings.
        scope.launch {
            core.changes.collectLatest {
                delay(SETTLE_MILLIS)
                update()
            }
        }
    }

    fun canRemind(): Boolean =
        notifications.areNotificationsEnabled() &&
            notifications.getNotificationChannel(CHANNEL).importance !=
                NotificationManager.IMPORTANCE_NONE

    /** Whether reminders are on that Android would not show. */
    suspend fun lackPermission(): Boolean =
        try {
            val settings = core.read { it.reminderSettings() }
            (settings.isMorningOn || settings.isEveningOn) && !canRemind()
        } catch (e: BridgeException) {
            core.fail(e)
            false
        }

    fun onShown() {
        scope.launch { update() }
    }

    /** Catches up with the alarm of [delivered], or with what the system announced, then [done]. */
    fun handle(delivered: CheckInPart?, done: () -> Unit) {
        scope.launch {
            try {
                update(delivered)
            } finally {
                done()
            }
        }
    }

    /** Gives the reminders whose time has come and sets the next ones. */
    private suspend fun update(delivered: CheckInPart? = null) = updating.withLock {
        // Before the time: one that rings in between has not rung yet.
        val nextAlarm = alarms.nextAlarmClock?.let { phoneTime(it.triggerTime) }
        val now = phoneTime(System.currentTimeMillis())
        try {
            val settings = core.read { it.reminderSettings() }
            CheckInPart.entries.forEach { part ->
                val isOn =
                    when (part) {
                        CheckInPart.MORNING -> settings.isMorningOn
                        CheckInPart.EVENING -> settings.isEveningOn
                    }
                if (isOn) remind(part, now, isLate = part != delivered)
                // One that is still shown goes once its check-in is done.
                shownDay(part)?.let { day ->
                    if (!core.read { it.needsReminder(day, part, now.local, isLate = false) }) {
                        notifications.cancel(part.notificationId)
                    }
                }
            }
            val reminders = core.read { it.nextReminders(keptAlarms(), now, nextAlarm) }
            keep(reminders.alarms)
            CheckInPart.entries.forEach { part ->
                setAlarm(part, reminders.next.find { it.part == part })
            }
        } catch (e: BridgeException) {
            core.fail(e)
        }
    }

    /**
     * Reminds if the time that was set has come, once. It [isLate] when Android has not delivered
     * its alarm: that is lost when the phone is off.
     */
    private suspend fun remind(part: CheckInPart, now: PhoneTime, isLate: Boolean) {
        val day = stored.getString(part.dayKey, null)?.let(LocalDate::parse) ?: return
        if (stored.getLong(part.atKey, Long.MAX_VALUE) > now.at) return
        val isNeeded = core.read { it.needsReminder(day, part, now.local, isLate) }
        forget(part)
        if (isNeeded) notifications.notify(part.notificationId, notification(part, day))
    }

    private fun shownDay(part: CheckInPart): LocalDate? =
        notifications.activeNotifications
            .find { it.id == part.notificationId }
            ?.notification
            ?.extras
            ?.getString(DAY)
            ?.let(LocalDate::parse)

    private fun notification(part: CheckInPart, day: LocalDate): Notification =
        Notification.Builder(context, CHANNEL)
            .setSmallIcon(part.icon)
            .setColor(Palette.accent.toArgb())
            .setContentTitle(context.getString(part.title))
            .setContentText(context.getString(part.question))
            // Others make no sound in the first minutes after a restart of the phone.
            .setCategory(Notification.CATEGORY_REMINDER)
            .setContentIntent(open(part, day))
            .setAutoCancel(true)
            .addExtras(Bundle().apply { putString(DAY, day.toString()) })
            .build()

    private fun open(part: CheckInPart, day: LocalDate) =
        PendingIntent.getActivity(
            context,
            part.notificationId,
            MainActivity.openCheckIn(context, day, part),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    private fun setAlarm(part: CheckInPart, reminder: Reminder?) {
        val alarm =
            PendingIntent.getBroadcast(
                context,
                part.notificationId,
                ReminderReceiver.intent(context, part),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
        if (reminder == null) {
            alarms.cancel(alarm)
            forget(part)
            return
        }
        // The later one when the clock is set back an hour, else it would come again and again.
        val at =
            reminder.at
                .atZone(ZoneId.systemDefault())
                .withLaterOffsetAtOverlap()
                .toInstant()
                .toEpochMilli()
        stored.edit {
            putString(part.dayKey, reminder.day.toString())
            putLong(part.atKey, at)
        }
        alarms.setOnTime(at, alarm)
    }

    private fun forget(part: CheckInPart) = stored.edit {
        remove(part.dayKey)
        remove(part.atKey)
    }

    private fun keptAlarms() =
        PhoneAlarms(
            rang = stored.getString(ALARM_RANG, null)?.let(LocalDateTime::parse),
            dropped = stored.getString(ALARM_DROPPED, null)?.let(LocalDateTime::parse),
            next =
                stored.getString(ALARM_NEXT_LOCAL, null)?.let {
                    PhoneTime(stored.getLong(ALARM_NEXT, 0), LocalDateTime.parse(it))
                },
        )

    private fun keep(alarms: PhoneAlarms) = stored.edit {
        putString(ALARM_RANG, alarms.rang?.toString())
        putString(ALARM_DROPPED, alarms.dropped?.toString())
        putString(ALARM_NEXT_LOCAL, alarms.next?.local?.toString())
        putLong(ALARM_NEXT, alarms.next?.at ?: 0)
    }

    private fun phoneTime(millis: Long) =
        PhoneTime(
            millis,
            LocalDateTime.ofInstant(Instant.ofEpochMilli(millis), ZoneId.systemDefault()),
        )
}

/** After the one of the habit timer. */
private val CheckInPart.notificationId: Int
    get() = 2 + ordinal

/** The day of the reminder that is set. */
private val CheckInPart.dayKey: String
    get() = "set_day_$name"

/** Its time, in UTC milliseconds. */
private val CheckInPart.atKey: String
    get() = "set_at_$name"
