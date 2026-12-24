---
status: in-progress
---

# Plan against actual

See for each workout and week of the plan what was really done, and whether the training is growing too fast. All of it is fixed calculation on data that is already on the phone.

## Behaviour

Workouts
- A Garmin activity completes a planned workout of its day: first one of the same type, then for runs, hikes and races any on foot, the longest first. One activity completes one workout. A walk is on foot.
- A workout below half its planned time, or distance if it has no time, is "shorter than planned". One on a past day without an activity is "not done", but only once the watch has uploaded that day, for which it waits a week.
- In the workout's sheet an activity can be linked or unlinked, and a workout without one can be marked as done, then with its planned values until an activity matches it. An unlinked activity never matches that workout again, another one can. What is set by hand stays, also after a sync or another plan with the workout in the same place, until it is taken back.
- Activities without a workout show below the day as extra and count too.
- The plan card on Health says what became of today's workouts and skips later ones that are done already.

Week
- Each target shows what is done, what is still planned and the target: hours and longest day on foot, climbing on foot and on tours. Time is moving time. In a filled week that is not over, what done and planned together lack is said, so missed time counts as missing until it is made up.
- The list of all weeks shows done against target for past weeks.

Treadmill
- An indoor activity on foot without climbing offers to enter it, in metres or as an incline in percent, from which Hugin works out the metres with the distance. It can be changed and removed, and a sync never overwrites it.

Load
- The Garmin training load of the last 7 days, all sports, against the weekly average of the last 28: "steady" up to 1.3, "rising" up to 1.5, above it "rising too fast", with the number. It needs 28 days since the first activity.
- Above 1.5 the plan card on Health says so and suggests an easier week. The plan is not changed.

Easy share
- A split bar of the week's time on foot: easy (zones 1 and 2), medium (3), hard (4 and 5), with a mark at 80 %.
- A completed easy run with more than half its time above zone 2 says "faster than planned".

## Acceptance

- [ ] With real data, hours, climbing, longest day and load of the last weeks match the script the plan came from.
- [x] Two workouts a day, a wrong match put right, no watch, no heart rate, treadmill and an activity deleted in Garmin all show something sensible.
- [x] Rust tests cover matching, sums, incline, the load at its limits and the easy share.

## Out of scope

- Changing the plan because of it (020), single intervals, pace goals, fitness estimates.

## Design

- Derived from the plan screen (017). `garmin` publishes its activities through `store`, as it does the daily numbers.
