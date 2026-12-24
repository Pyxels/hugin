---
status: done
---

# Habits from Garmin

A habit such as "8,000 steps" or "Go running" completes itself from the imported Garmin data.

## Behaviour

Setting up
- The habit form offers a source: by hand, steps, night's sleep, intensity minutes, floors or workout. All but by hand come from Garmin, and the form says so. Without a Garmin key, choosing one opens the Garmin settings; back with a key it is chosen, and what was typed is still there.
- The source sets the type: steps, floors and intensity minutes are counted, sleep is timed, a workout is yes/no. Every schedule works. There is no play button.
- Plus and minus go by 1,000 steps, 30 minutes of sleep, 10 intensity minutes, 1 floor and 10 minutes of a workout.
- A workout has a type, from those already imported or "any", and an optional minimum duration one activity has to reach.
- On creation "Count earlier days" is offered, on by default. With it, imported days before the creation fill the calendar and the streak, under the first rule.
- A changed source applies from today, like a changed target.

Completing
- The day's amount is what Garmin says, without naps for sleep, and with vigorous intensity minutes counted twice as Garmin does. A workout counts for the day it started on.
- When Garmin corrects a day, or corrects or deletes an activity, the amount, tick and streak follow.
- An entry by hand (circle, amount, clear or skip) wins over Garmin for that day. Tapping the circle again after completing leaves the day to Garmin again. The habit's sheet then offers "Use Garmin again", which asks before it drops the entry.
- A past day that no sync has completed yet is open, not missed. A day without data after that is missed. A sync completes yesterday only if the watch has uploaded all of it, else a sync a day later does.
- While nothing syncs, days without data stay open and the streak pauses.
- The row shows where the amount comes from ("From Garmin, 6,240 so far").

Data
- The values come from `daily_metric`. Workouts are published there per type as the longest duration of the day.

## Acceptance

- [x] Each source completes a habit after a sync, without opening the habit.
- [x] A corrected or deleted activity takes the tick back, a day entered by hand stays.
- [x] Rust tests cover each source, hand entries over Garmin and back, days not synced yet, and counting earlier days or not.

## Out of scope

- Rules on several values, upper limits, bedtimes, other Garmin values.

## Design

- `screens/habits`, `screens/today`. Source picker and "Use Garmin again": derived.
