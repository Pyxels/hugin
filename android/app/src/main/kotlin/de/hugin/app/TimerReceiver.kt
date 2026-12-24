package de.hugin.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

private const val TIMER_ID = "timer_id"

/**
 * The alarm at the target, the buttons of the notification, and Android when the clock is set,
 * after a restart and after an update of the app, which takes the notification away.
 */
class TimerReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        val timer = (context.applicationContext as HuginApp).habitTimer
        timer.handle(intent.action, intent.getStringExtra(TIMER_ID)) { pending.finish() }
    }

    companion object {
        const val REACHED = "de.hugin.app.TIMER_REACHED"
        const val PAUSE = "de.hugin.app.TIMER_PAUSE"
        const val RESUME = "de.hugin.app.TIMER_RESUME"
        const val STOP = "de.hugin.app.TIMER_STOP"

        fun intent(context: Context, action: String, timerId: String?): Intent =
            Intent(context, TimerReceiver::class.java)
                .setAction(action)
                // Else it can wait behind the broadcasts in the background.
                .addFlags(Intent.FLAG_RECEIVER_FOREGROUND)
                .putExtra(TIMER_ID, timerId)
    }
}
