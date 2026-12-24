package de.hugin.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import de.hugin.bridge.CheckInPart

private const val PART = "part"

/**
 * The alarms of the reminders, and Android when the phone's alarm clock, its time or its time zone
 * changes, after a restart and after an update of the app.
 */
class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        val reminders = (context.applicationContext as HuginApp).checkInReminders
        val part =
            if (intent.action != REMIND) null
            else CheckInPart.entries.find { it.name == intent.getStringExtra(PART) }
        reminders.handle(part) { pending.finish() }
    }

    companion object {
        private const val REMIND = "de.hugin.app.REMIND"

        fun intent(context: Context, part: CheckInPart): Intent =
            Intent(context, ReminderReceiver::class.java)
                .setAction(REMIND)
                // Else it can wait behind the broadcasts in the background.
                .addFlags(Intent.FLAG_RECEIVER_FOREGROUND)
                .putExtra(PART, part.name)
    }
}
