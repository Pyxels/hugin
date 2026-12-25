---
status: in-progress
---

# Health: against your normal

Health shows this morning against what is normal for you: what is inside folds into one line, what is outside grows with its history. It replaces the main screen of 006.

## Behaviour

Normal
- The limits are those of the morning signal (015) and of the load (019); Health has none of its own. Low: sleep under 6 h without naps, score under 60, HRV below Garmin's balanced range, highest Body Battery under 50. High: resting heart rate at least 5 above its usual, load above 1.3. HRV above its range says "High" and is no flag.
- Usual is the median of the 28 days before, from 14 values on. "16 below your usual" is measured from it. Load is said as a factor.
- Every day is judged by the range it had then.
- "For 3 days" counts back from today while the value is outside. Days without a value are skipped and not counted, more than 3 in a row end it.
- Sleep needed is the sum over 7 nights of need minus sleep and naps; more sleep counts against it. Nights without data are left out and named: "6 of 7 nights". Below 0 it says "more than needed".

Screen, from the top
- Training card (028), missing data or the check-in, a workout done today, Body Battery, values, sleep needed and load, links.
- Outside come load, HRV, resting heart rate, sleep, score, Body Battery, each a row over the same last 14 days. From three rows on a dotted line marks where the first began. The score shows only when it is outside.
- When the training card names values already, a row leads with how long; otherwise with the number.
- While the morning check-in is on offer there are always the same four rows, without a count, a "since" or a verdict. Finishing or dismissing it ends that.
- The signal stands only in the training card.
- A workout done today stays until the day ends, with its effort if it was planned, whole if not.
- Body Battery now shows from 12:00 or after a workout.

Missing data
- "Not here yet": the newest watch data is older than the late end of the middle 80 % of the wake times of the 28 days before, with under 14 nights 10:00. Yesterday's values are grey rings with their day.
- "Watch not worn": newer watch data but no night. Dashes, and no button.
- Without last night no signal can come, so the check-in row does not promise one.
- In the first 14 nights values are dots without a band; load needs 28 days.
- Without a key: connecting, and Past check-ins. A removed key keeps old data, each with its day. Without a plan only the top card differs.

Gone
- Stress, steps, floors, active calories and the stages leave Health. They are imported as before, for habits, calories and the coach.

## Acceptance

- [x] Screens 01 to 12 and 50 are there with made-up data, also at 360 dp and a font of 200 %.
- [x] Health, the check-in and the training card never disagree about a value or a limit.
- [x] No verdict shows before the check-in is finished or dismissed.
- [x] Rust tests cover each limit, usual with too few values, days in a row with gaps, sleep needed with missing nights, and not here yet against not worn.

## Out of scope

- The pages behind it (032, 033), a recovery score, new requests to Garmin.

## Design

- `screens/health/` 01 to 12, 50. Words: normal, usual, outside, low, high, needed, load. Not: baseline, score for recovery, deviation, target.
