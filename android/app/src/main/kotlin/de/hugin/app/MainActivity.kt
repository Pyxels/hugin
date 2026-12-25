package de.hugin.app

import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import de.hugin.app.ui.App
import de.hugin.app.ui.AppLocale
import de.hugin.app.ui.HabitOnDay
import de.hugin.app.ui.checkins.CheckInOnDay
import de.hugin.app.ui.theme.HuginTheme
import de.hugin.bridge.CheckInPart
import java.time.LocalDate
import java.time.format.DateTimeParseException

class MainActivity : ComponentActivity() {
    private var habitToOpen by mutableStateOf<HabitOnDay?>(null)
    private var checkInToOpen by mutableStateOf<CheckInOnDay?>(null)

    /** The app is English whatever the phone's language is: numbers and dates follow the texts. */
    override fun attachBaseContext(base: Context) {
        val config = Configuration(base.resources.configuration).apply { setLocale(AppLocale) }
        super.attachBaseContext(base.createConfigurationContext(config))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // The app is light only, so the system bars always get dark icons.
        val bars = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        val app = application as HuginApp
        // One that Android brings back has shown what was tapped already.
        val isFromRecents = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (savedInstanceState == null && !isFromRecents) openTapped(intent)
        setContent {
            HuginTheme {
                App(
                    app.core,
                    app.foodLogger,
                    app.productFinder,
                    app.backup,
                    app.planImport,
                    app.garmin,
                    app.claude,
                    app.labelReader,
                    app.mealReader,
                    app.coach,
                    app.habitTimer,
                    app.checkInReminders,
                    app.feedback,
                    habitToOpen,
                    onHabitOpened = { habitToOpen = null },
                    checkInToOpen,
                    onCheckInOpened = { checkInToOpen = null },
                )
            }
        }
    }

    override fun onStart() {
        super.onStart()
        (application as HuginApp).steps.appShown()
    }

    override fun onStop() {
        super.onStop()
        // Not when it is only turned.
        if (!isChangingConfigurations) (application as HuginApp).steps.appHidden()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        openTapped(intent)
    }

    /** What the notification behind the [intent] is about. */
    private fun openTapped(intent: Intent) {
        // Any app can send one, with anything in it.
        val day =
            try {
                LocalDate.parse(intent.getStringExtra(DAY) ?: return)
            } catch (_: DateTimeParseException) {
                return
            }
        // Tomorrow is left, for the clock may have been set back since.
        if (day !in EARLIEST..currentDay().plusDays(1)) return
        intent.getStringExtra(HABIT_ID)?.let { habitToOpen = HabitOnDay(it, day) }
        val checkIn = intent.getStringExtra(CHECK_IN)
        CheckInPart.entries
            .find { it.name == checkIn }
            ?.let { checkInToOpen = CheckInOnDay(day, it) }
    }

    companion object {
        private const val HABIT_ID = "habit_id"
        private const val CHECK_IN = "check_in"
        private const val DAY = "day"
        private val EARLIEST = LocalDate.of(2000, 1, 1)

        /** Opens the sheet of a habit over whatever is shown. */
        fun openHabit(context: Context, id: String, day: LocalDate): Intent =
            open(context, day).putExtra(HABIT_ID, id)

        /** Opens the sheet of a check-in over whatever is shown. */
        fun openCheckIn(context: Context, day: LocalDate, part: CheckInPart): Intent =
            open(context, day).putExtra(CHECK_IN, part.name)

        private fun open(context: Context, day: LocalDate) =
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
                .putExtra(DAY, day.toString())
    }
}
