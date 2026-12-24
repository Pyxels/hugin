---
status: done
---

# Habit timer

Time a habit such as "Stretch 20 min" with a timer that keeps running while the phone is locked and logs the minutes itself.

## Behaviour

- Timed habits have a play button in their row on Today and the Habits screen, and on the habit's sheet. It is shown for today only, and the circle still completes the habit in one tap.
- While it runs, the row and the habit's sheet show the running total in minutes and seconds, the filling bar, and pause and stop. Today shows a habit whose timer runs also when it is not due, without counting it.
- Stop adds the time, rounded to the nearest minute, to the amount of the day the timer was started on. Discard, on the habit's sheet, ends it without logging.
- The timer counts on from what the day already has. When the total reaches the target the phone vibrates and plays the notification sound once, the habit counts as done, and the timer runs on until stopped. A habit that was already done gives no signal.
- One timer runs at a time. Starting another stops and logs the first.
- Completing, clearing or skipping the day by hand ends its timer without logging it. Tapping the circle again after completing brings the time back as an amount. Clearing and skipping would lose its time, so they ask first, as Discard does.
- An amount set by hand replaces what the day has logged; the timer's own time still comes on top. A target reached by hand gives no signal.
- Archiving a habit stops and logs its timer. So does another type, which then treats the day as any type change does. Deleting it, an import and its undo end it without logging.
- The total stops at 24 hours. A clock set back never takes logged or paused time away.
- A notification shows the habit, the running time, pause and stop. Tapping it opens the habit. Permission for it is asked at the first start; without it the timer still runs and logs, but may not signal. There is one notification: at the target it makes the sound and stays.
- The running timer is stored in the core, so it survives closing the app. After a phone restart or an app update its notification and signal come back by themselves. A target passed meanwhile is signalled then.

## Acceptance

- [x] With the screen locked and the app swiped away, the signal comes within a few seconds of the target and the minutes are right.
- [x] Pause, stop and discard work from the row, the habit's sheet and the notification, where each offers them.
- [x] Rust tests cover the total with pauses and an earlier amount, rounding, and a timer running past midnight.

## Out of scope

- Countdown, intervals, timers for counted habits, starting from outside the app.

## Design

- Row: `screens/habits`, `screens/today` plus the play button. Running state and notification: derived.
