---
status: done
---

# Health screen

See last night's sleep, today's body metrics and recent activities at a glance.

## Behaviour

- The bottom bar gets the Health tab. Its header shows the last sync and the sync button, or why the last sync failed.
- When the watch had sent nothing for more than 3 hours before the last sync that got the daily summaries, a notice says until when there is watch data and opens the Garmin Connect app. Without that app it is only text. Back from Garmin Connect, Hugin syncs once by itself, however recent the last sync, but not after a rejected key or while Garmin is not to be asked.
- Sleep: duration of the night without naps, start to end, score, the four stages as a split bar with times. A nap shows as an extra line ("+ 25 min nap"), but not without a night on its day.
- The last seven nights are bars, each with its own mark for the sleep Garmin says was needed.
- Metrics: resting heart rate and HRV with a 7-day line, average stress and latest Body Battery as bars out of 100, steps against that day's Garmin step goal, active calories against their average of the last 30 days, without those the watch was not worn on. Goal and average stand under their bars.
- Activities: the latest ten with type, day, distance if any, duration and calories. "All" opens the full list.
- A metric without data for today shows the latest value with its day, or a dash if there is none in 7 days.
- Without a key the screen explains what it is for, or that no new data arrives, and opens Settings. During the first import, cards fill as data arrives.
- Today gets the sleep card beside the weight card, and the row with steps, resting heart rate and Body Battery. All of them open Health.

## Acceptance

- [x] Sleep, metrics and activities match Garmin Connect for the same day.
- [x] No key, first import, offline, no sleep last night and a day without the watch all show something sensible.
- [x] Rust tests cover which night and value a day shows when data is missing, and the averages.

## Out of scope

- Detail screens per night, metric or activity; training values, breathing and blood oxygen are stored but not shown.

## Design

- `screens/health`, `screens/today`. The sleep need marks replace the fixed 7 h line. Empty and error states, activity list: derived.
