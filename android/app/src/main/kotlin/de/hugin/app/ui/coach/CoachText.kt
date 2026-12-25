package de.hugin.app.ui.coach

import androidx.annotation.StringRes
import de.hugin.app.R
import de.hugin.bridge.CoachReady

/** A ready question as it is put in the field. */
@get:StringRes
val CoachReady.text: Int
    get() =
        when (this) {
            CoachReady.REVIEW_WEEK -> R.string.coach_ready_review_week
            CoachReady.PAIN -> R.string.coach_ready_pain
            CoachReady.BAD_NIGHT -> R.string.coach_ready_bad_night
            CoachReady.LOW_HRV -> R.string.coach_ready_low_hrv
            CoachReady.HIGH_HEART_RATE -> R.string.coach_ready_high_heart_rate
            CoachReady.LOW_BATTERY -> R.string.coach_ready_low_battery
            CoachReady.HARD_TOMORROW -> R.string.coach_ready_hard_tomorrow
            CoachReady.TOO_MUCH -> R.string.coach_ready_too_much
            CoachReady.LESS_TIME -> R.string.coach_ready_less_time
            CoachReady.NEXT_RACE -> R.string.coach_ready_next_race
            CoachReady.START -> R.string.coach_ready_start
            CoachReady.PROGRESS -> R.string.coach_ready_progress
        }
