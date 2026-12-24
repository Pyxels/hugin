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
import de.hugin.bridge.MorningReminder
import de.hugin.bridge.PhoneAlarms
import de.hugin.bridge.PhoneTime
import de.hugin.bridge.Reminder
import de.hugin.bridge.ReminderSettings
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

private const val CHANNEL = "check_ins"
private const val DAY = "day"

/** A check-in writes with every answer; the alarms wait until it pauses. */
private const val SETTLE_MILLIS = 300L

private const val MORNING_ON = "morning_on"
private const val MORNING_MINUTES = "morning_minutes"
private const val MORNING_FIXED = "morning_fixed"
private const val EVENING_ON = "evening_on"
private const val EVENING_FIXED = "evening_fixed"
private const val ALARM_RANG = "alarm_rang"
private const val ALARM_DROPPED = "alarm_dropped"
private const val ALARM_NEXT = "alarm_next"
private const val ALARM_NEXT_LOCAL = "alarm_next_local"

data class ReminderState(
    val isMorningOn: Boolean = false,
    /** After the alarm clock. */
    val minutes: Int = 30,
    /** Without an alarm. */
    val morningTime: LocalTime = LocalTime.of(9, 30),
    val isEveningOn: Boolean = false,
    val eveningTime: LocalTime = LocalTime.of(21, 30),
)

/**
 * Reminds of the check-ins. The core says when, from the phone's alarm clock and the settings kept
 * here; Android keeps the alarms, so nothing of the app has to run meanwhile.
 */
class CheckInReminders(private val context: Context, private val core: Core) {
    private val scope = MainScope()
    private val alarms = context.getSystemService(AlarmManager::class.java)
    private val notifications = context.getSystemService(NotificationManager::class.java)
    private val stored by lazy { context.getSharedPreferences("reminders", Context.MODE_PRIVATE) }

    private val _state = MutableStateFlow<ReminderState?>(null)
    /** Null until it is read. */
    val state: StateFlow<ReminderState?> = _state

    /** Held while setting the alarms, so that an older state never replaces a newer one. */
    private val updating = Mutex()

    init {
        val name = context.getString(R.string.check_in_channel)
        val channel = NotificationChannel(CHANNEL, name, NotificationManager.IMPORTANCE_DEFAULT)
        channel.setShowBadge(false)
        notifications.createNotificationChannel(channel)
        // Any write can finish, dismiss or delete a check-in.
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

    fun onShown() {
        scope.launch { update() }
    }

    fun set(state: ReminderState) {
        _state.value = state
        stored.edit {
            putBoolean(MORNING_ON, state.isMorningOn)
            putInt(MORNING_MINUTES, state.minutes)
            putString(MORNING_FIXED, state.morningTime.toString())
            putBoolean(EVENING_ON, state.isEveningOn)
            putString(EVENING_FIXED, state.eveningTime.toString())
        }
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

    private suspend fun load(): ReminderState =
        _state.value
            ?: withContext(Dispatchers.IO) {
                    val default = ReminderState()
                    ReminderState(
                        stored.getBoolean(MORNING_ON, default.isMorningOn),
                        stored.getInt(MORNING_MINUTES, default.minutes),
                        stored.getString(MORNING_FIXED, null)?.let(LocalTime::parse)
                            ?: default.morningTime,
                        stored.getBoolean(EVENING_ON, default.isEveningOn),
                        stored.getString(EVENING_FIXED, null)?.let(LocalTime::parse)
                            ?: default.eveningTime,
                    )
                }
                .let { read ->
                    // One that was set meanwhile wins.
                    _state.compareAndSet(null, read)
                    _state.value ?: read
                }

    /** Gives the reminders whose time has come and sets the next ones. */
    private suspend fun update(delivered: CheckInPart? = null) = updating.withLock {
        val state = load()
        // Before the time: one that rings in between has not rung yet.
        val nextAlarm = alarms.nextAlarmClock?.let { phoneTime(it.triggerTime) }
        val now = phoneTime(System.currentTimeMillis())
        val settings =
            ReminderSettings(
                MorningReminder(state.minutes.toUInt(), state.morningTime).takeIf {
                    state.isMorningOn
                },
                state.eveningTime.takeIf { state.isEveningOn },
            )
        try {
            CheckInPart.entries.forEach { part ->
                val isOn =
                    when (part) {
                        CheckInPart.MORNING -> state.isMorningOn
                        CheckInPart.EVENING -> state.isEveningOn
                    }
                if (isOn) remind(part, now, isLate = part != delivered)
                // One that is still shown goes once its check-in is done.
                shownDay(part)?.let { day ->
                    if (!core.read { it.needsReminder(day, part, now.local, isLate = false) }) {
                        notifications.cancel(part.notificationId)
                    }
                }
            }
            val reminders = core.read { it.nextReminders(keptAlarms(), now, nextAlarm, settings) }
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
