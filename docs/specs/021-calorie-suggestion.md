---
status: in-progress
---

# Calories for training

When the planned week is clearly harder or lighter than usual, Hugin suggests more or fewer calories for it. All of it is fixed calculation, without Claude.

## Behaviour

How much
- The learned expenditure (011) already contains the usual training, so only the difference to it counts.
- Burn of a planned workout: its time, or its distance at the usual speed, times the calories per hour of the own activities of that type: the median of the last 90 days, without the resting share of 1 kcal per kg and hour. With fewer than 3 such activities it is 8 kcal per kg and hour for runs and races, 7 for touring, 6 for bike, 5 for hikes, 4 for strength and other. With neither time nor distance it takes as long as usual, else an hour.
- A workout that was missed, done shorter or as another type counts with what was really done.
- Usual: the burn of the activities done in the 28 days before Monday, divided by 4. Walks and other activities count only if they completed a planned workout. It needs 28 days since the first activity and Sunday uploaded to its end, and stays fixed for the week.
- Suggested is half the difference between the planned week and the usual one. Less than 350 kcal in the week, or a difference under 15 %, suggests nothing.

Which days
- More: the days whose planned burn is above a seventh of the usual week share it, in proportion to how far they are above. A day gets at most 50 % more; what does not fit goes to the other such days, else it is left out.
- Less: every day gives up the same. The limits of 011 hold for each day, and what they stop is left out.
- A day's share under 50 kcal goes to the other days in the same way, else it is left out.
- It comes on top of the day's target, higher days included. Each day is rounded to 10. Protein and fat stay, carbs take the difference.

Suggestion
- From Monday a card of its own on Today, Food and the targets screen, beside a proposal of 011: "Hard week: 900 kcal more, Sat +600, Wed +300", with the planned and the usual hours. Accept or decline, each on its own.
- It counts from the day it is accepted; days before keep their target. Without an answer nothing changes, and it ends with the week. A plan changed during the week can bring it up later, but once declined it stays away until Monday.
- Once accepted it follows the plan by itself: when workouts are moved, changed, skipped or refitted (018, 020), today and the days to come are worked out anew. Past days never change. It never turns from more to less or back. If nothing is left to suggest, the normal targets return.
- A new goal, target or expenditure keeps it, on top of the new numbers.
- On Today and Food such a day says "+600 for training". The targets screen shows it in the bars of the week and can take it back.
- Without a goal or a plan for the week none of this shows.

## Acceptance

- [ ] A hard and a light week of the real plan each give a sensible suggestion that can be accepted, declined and taken back.
- [x] Moving, shortening and skipping a workout changes the days to come, never past ones.
- [x] It works together with higher days, an open proposal and a new goal.
- [x] Rust tests cover the burn with and without own activities, the usual week, both thresholds, sharing, every limit, rounding and following the plan.

## Out of scope

- Raising a target after an unplanned activity, what to eat before or during a workout, loading carbs before a race.

## Design

- Derived from the proposal card and the targets screen (011). `training` publishes the planned burn per day through `store`, as `garmin` does its activities (019).
