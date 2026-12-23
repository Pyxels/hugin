package de.hugin.app

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Bundle
import android.text.format.DateUtils
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.ui.graphics.toArgb
import de.hugin.app.ui.duration
import de.hugin.app.ui.theme.Palette
import de.hugin.bridge.BridgeException
import de.hugin.bridge.RunningTimer
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

private const val RUNNING_CHANNEL = "timer"
private const val TARGET_CHANNEL = "timer_target"
private const val NOTIFICATION_ID = 1
private const val TIMER_ID = "timer_id"

/** Holding a button of an amount writes many times a second, and Android drops updates then. */
private const val SETTLE_MILLIS = 300L

/** 12:34, or 1:02:34 from an hour on, as the clock in a notification counts. */
fun timerText(millis: Long): String =
    DateUtils.formatElapsedTime(millis / DateUtils.SECOND_IN_MILLIS)

/**
 * Gives the timer in the core its notification and the alarm at the target. Android keeps both, so
 * nothing of the app has to run meanwhile.
 */
class HabitTimer(private val context: Context, private val core: Core) {
    private val scope = MainScope()
    private val alarms = context.getSystemService(AlarmManager::class.java)
    private val notifications = context.getSystemService(NotificationManager::class.java)

    /** Held while showing, so that an older state never replaces a newer one. */
    private val showing = Mutex()

    init {
        // The most important after the least, for the settings of the app list them in this order.
        channel(RUNNING_CHANNEL, R.string.timer_channel, NotificationManager.IMPORTANCE_LOW)
        channel(TARGET_CHANNEL, R.string.timer_channel_target, NotificationManager.IMPORTANCE_HIGH)
        // Any write can start, change or end the timer.
        scope.launch {
            core.changes.collectLatest {
                delay(SETTLE_MILLIS)
                show()
            }
        }
    }

    private fun channel(id: String, @StringRes name: Int, importance: Int) {
        val channel = NotificationChannel(id, context.getString(name), importance)
        channel.enableVibration(importance == NotificationManager.IMPORTANCE_HIGH)
        channel.setShowBadge(false)
        notifications.createNotificationChannel(channel)
    }

    /** Whether the target can be signalled. */
    fun canSignal(): Boolean =
        notifications.areNotificationsEnabled() &&
            notifications.getNotificationChannel(TARGET_CHANNEL).importance !=
                NotificationManager.IMPORTANCE_NONE

    /** Brings back what a forced stop took away, and signals where an exact alarm is refused. */
    fun onShown() {
        scope.launch { catchUp() }
    }

    /** After the permission for notifications was given. */
    fun onPermission() {
        scope.launch { show() }
    }

    /** Runs [action] of a notification or the system, then [done]. */
    fun handle(action: String?, timerId: String?, done: () -> Unit) {
        scope.launch {
            try {
                if (timerId != null) {
                    core.write {
                        when (action) {
                            TimerReceiver.PAUSE -> it.pauseTimer(timerId)
                            TimerReceiver.RESUME -> it.resumeTimer(timerId)
                            TimerReceiver.STOP -> it.stopTimer(timerId)
                        }
                    }
                }
                catchUp()
            } catch (e: BridgeException) {
                core.fail(e)
            } finally {
                done()
            }
        }
    }

    private suspend fun catchUp() {
        val signals =
            try {
                core.write { it.catchUpTimer() }
            } catch (e: BridgeException) {
                core.fail(e)
                false
            }
        // The announced write shows it too, but maybe only after the receiver is done.
        show(signals)
    }

    private suspend fun show(signals: Boolean = false) = showing.withLock {
        val timer =
            try {
                core.read { it.runningTimer() }
            } catch (e: BridgeException) {
                core.fail(e)
                return@withLock
            }
        setAlarm(timer?.reachesAt)
        if (timer == null) {
            notifications.cancel(NOTIFICATION_ID)
            return@withLock
        }
        val channel = if (signals || hasSignalled(timer)) TARGET_CHANNEL else RUNNING_CHANNEL
        notifications.notify(NOTIFICATION_ID, notification(timer, channel, signals))
    }

    /**
     * Whether the notification that signalled the target of [timer] is still there. It stays on its
     * channel, for one that is new there makes a sound.
     */
    private fun hasSignalled(timer: RunningTimer) =
        notifications.activeNotifications.any {
            it.id == NOTIFICATION_ID &&
                it.notification.channelId == TARGET_CHANNEL &&
                it.notification.extras.getString(TIMER_ID) == timer.id
        }

    private fun notification(
        timer: RunningTimer,
        channel: String,
        signals: Boolean,
    ): Notification {
        val countsFrom = timer.countsFrom
        val builder =
            Notification.Builder(context, channel)
                .setSmallIcon(R.drawable.ic_timer)
                .setColor(Palette.accent.toArgb())
                .setContentTitle(timer.name)
                // Others make no sound in the first minutes after a restart of the phone.
                .setCategory(Notification.CATEGORY_REMINDER)
                .setContentIntent(open(timer))
                .setOngoing(true)
                .setOnlyAlertOnce(!signals)
                .addExtras(Bundle().apply { putString(TIMER_ID, timer.id) })
        if (countsFrom == null) {
            builder
                .setContentText(context.getString(R.string.timer_paused, timerText(timer.total)))
                .setShowWhen(false)
                .addAction(action(TimerReceiver.RESUME, timer))
        } else {
            val target = context.resources.duration(timer.target)
            builder
                .setContentText(
                    if (timer.done) reachedText(timer)
                    else context.getString(R.string.timer_target, target)
                )
                .setWhen(countsFrom)
                .setShowWhen(true)
                .setUsesChronometer(true)
                .addAction(action(TimerReceiver.PAUSE, timer))
        }
        return builder.addAction(action(TimerReceiver.STOP, timer)).build()
    }

    private fun reachedText(timer: RunningTimer) =
        context.getString(R.string.timer_reached, context.resources.duration(timer.target))

    private fun action(name: String, timer: RunningTimer): Notification.Action {
        val (icon, label) =
            when (name) {
                TimerReceiver.PAUSE -> R.drawable.ic_pause to R.string.timer_pause
                TimerReceiver.RESUME -> R.drawable.ic_play to R.string.timer_resume
                else -> R.drawable.ic_stop to R.string.timer_stop
            }
        return action(icon, label, broadcast(name, timer.id))
    }

    private fun action(@DrawableRes icon: Int, @StringRes label: Int, intent: PendingIntent) =
        Notification.Action.Builder(
                Icon.createWithResource(context, icon),
                context.getString(label),
                intent,
            )
            .build()

    private fun open(timer: RunningTimer) =
        PendingIntent.getActivity(
            context,
            0,
            MainActivity.openHabit(context, timer.habitId, timer.day),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    private fun broadcast(action: String, timerId: String?) =
        PendingIntent.getBroadcast(
            context,
            0,
            TimerReceiver.intent(context, action, timerId),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    private fun setAlarm(at: Long?) {
        val alarm = broadcast(TimerReceiver.REACHED, timerId = null)
        if (at == null) {
            alarms.cancel(alarm)
        } else if (
            Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms()
        ) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, alarm)
        } else {
            // Only on Android 12, where it can be taken away: then minutes late.
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, alarm)
        }
    }
}
