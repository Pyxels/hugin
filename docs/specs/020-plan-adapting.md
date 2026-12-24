---
status: in-progress
---

# Adapting the plan

The plan follows real life by fixed rules: missed hours are spread over the week, and a bad morning offers an easier day.

## Behaviour

Missed workouts
- When an easy run or hike of this week was not done or was shorter than planned, Hugin spreads its missing time and climbing over the easy runs and hikes still to come this week, by the rules of 018. What does not fit is left out and said in the week.
- Never made up: hard workouts, the long one, races, and anything of a past week. Only workouts that were filled change: those entered, imported or changed by hand and today's stay as they are; it does not ask.
- It is worked out anew from the planned week each time, so an activity that arrives late takes its share back. A workout counts as shorter against the size it had on its day.
- It holds back while the last signal is amber or red, after noticeable pain in the last morning check-in, and while the load rises too fast. Meanwhile the days to come have their planned sizes. Only check-ins of the last 7 days count. The week says why. If a workout has already got its share, it says that nothing more is added, and once put back that the rest of the week is as planned.
- The week says what was changed, such as "35 min from Tuesday added", and can be put back, for the rest of the week.

Bad mornings
- On amber or red, or with noticeable pain, today's hard workouts offer "Make it easy", on red and with pain also "Rest instead": in the result of the morning check-in and on the plan card on Health. A race only gets a line to take care.
- Easy keeps time and distance. Rest marks the workout as skipped on purpose, and it is not made up.
- One tap changes it, another takes it back. Nothing happens without a tap.
- Without a signal and without pain, nothing is offered.

## Acceptance

- [ ] A missed easy run is spread, a late activity takes it back, and each reason to hold back stops it with its explanation.
- [ ] Amber, red and pain offer the right choices in both places, and each can be taken back.
- [ ] Without check-ins, Garmin or a plan everything else works as before.
- [ ] Rust tests cover spreading, taking back, every reason to hold back, and what is offered for which signal.

## Out of scope

- Moving workouts to other days, changing later weeks, the coach.

## Design

- Derived from the plan screen (017) and the check-in result (015).
