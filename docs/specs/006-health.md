---
status: done
---

# Health on Today

See last night's sleep and today's body metrics at a glance. The Health screen itself is 031 to 033.

## Behaviour

- The bottom bar gets the Health tab. Its header shows until when there is watch data and the sync button, or why the last sync failed.
- Back from Garmin Connect, Hugin syncs once by itself, however recent the last sync, but not after a rejected key or while Garmin is not to be asked.
- Today gets the sleep card beside the weight card, with the duration of the night without naps, score and stages, and a row with steps against that day's Garmin step goal, resting heart rate with a 7-day line and the latest Body Battery. All of them open Health.
- A metric without data for today shows the latest value with its day, or a dash if there is none in 7 days.

## Acceptance

- [x] Sleep and metrics match Garmin Connect for the same day.
- [x] No key, first import, offline, no sleep last night and a day without the watch all show something sensible.
- [x] Rust tests cover which night and value a day shows when data is missing.

## Design

- `screens/today`. Empty and error states: derived.
