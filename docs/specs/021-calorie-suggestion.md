---
status: in-progress
---

# Calories for training

When the planned week is clearly harder or lighter than usual, its days get more or fewer calories, once the user said yes to that. All of it is fixed calculation, without Claude.

## Behaviour

How much
- The learned expenditure (011) already contains the usual training, so only the difference to it counts.
- Burn of a planned workout: its time, or its distance at the usual speed, times the calories per hour of the own activities of that type: the median of the last 90 days, without the resting share of 1 kcal per kg and hour. With fewer than 3 such activities it is 8 kcal per kg and hour for runs and races, 7 for touring, 6 for bike, 5 for hikes, 4 for strength and other. With neither time nor distance it takes as long as usual, else an hour.
- A workout that was missed, done shorter or as another type counts with what was really done.
- Usual: the burn of the activities done in the 28 days before Monday, divided by 4. Walks and other activities count only if they completed a planned workout. It needs 28 days since the first activity and Sunday uploaded to its end, and stays fixed for the week.
- The change is half the difference between the planned week and the usual one. Less than 350 kcal in the week, or a difference under 15 %, changes nothing.

Which days
- More: the days whose planned burn is above a seventh of the usual week share it, in proportion to how far they are above. A day gets at most 50 % more; what does not fit goes to the other such days, else it is left out.
- Less: every day gives up the same. The limits of 011 hold for each day, and what they stop is left out.
- A day's share under 50 kcal goes to the other days in the same way, else it is left out.
- It comes on top of the day's target, higher days included. Each day is rounded to 10. Protein and fat stay, carbs take the difference.

Following
- The first time there is something to change, Today and the targets screen ask: "Should calories follow training?", with the days of this week. After a yes they follow in every week, more or fewer, within the limits above; after a no it never asks again. Who had accepted the last weekly suggestion has said yes. The targets screen has the switch.
- It counts from the day of the answer. When workouts are moved, changed, skipped or refitted (018, 020, 027), today and the days to come are worked out anew. Past days never change. Switched off, the normal targets return from today on.
- A new goal, target or expenditure keeps it, on top of the new numbers.
- Today and Training say "+350 kcal" on such a day, Food also for which workout. The switch on the targets screen names the days of this week.
- Without a goal or a plan for the week none of this shows.

## Acceptance

- [ ] A hard and a light week of the real plan each give a sensible change, which can be switched off and on.
- [x] Moving, shortening and skipping a workout changes the days to come, never past ones.
- [x] It works together with higher days, an open proposal and a new goal.
- [x] Rust tests cover the burn with and without own activities, the usual week, both thresholds, sharing, every limit, rounding and following the plan.

## Out of scope

- Raising a target after an unplanned activity, what to eat before or during a workout, loading carbs before a race.

## Design

- Derived from the proposal card and the targets screen (011). `training` publishes the planned burn per day through `store`, as `garmin` does its activities (019).
