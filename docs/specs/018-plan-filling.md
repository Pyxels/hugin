---
status: done
---

# Filling plan weeks

Hugin fills the days of a week from a typical week and fits them to the week's targets. All of it is fixed calculation, without Claude: the same input always gives the same week.

## Behaviour

Typical weeks
- A typical week has a name, such as "Build", and workouts on weekdays. One easy workout can be the long one. One of them is the usual week: it fills every week that has a goal, unless the week names another one or none (027).

Filling
- A week is filled when its targets, its typical week or a key date in it change. Only days after today are filled. Days gone by before the week was filled, time off of this week that has begun, and what was missed never make the others longer than they are planned; only a higher goal does.
- On a race day the race is the only workout. On time off nothing is filled in, also today unless it is done. Once time off no longer covers today, what it took from today is back as it was, unless something alike was entered.
- The long workout takes the longest day of the week as its distance; its time grows with it, and it gets at most 100 m of climbing per km. A kept run, hike or race on foot of the user takes its place if it has at least 90 % of the longest day, a hard one all of it, or any half of it on the same day; without a time or climbing it counts with the usual one.
- Hard workouts, strength, bike and races keep their size. The hours still missing are spread over the other easy runs and hikes in proportion to their usual time, and the climbing over the easy workouts that usually have some, the long one included.
- In the week of a race on foot without a time, until it is done, missed or skipped, no other run or hike gets longer than usual, however high the goal; the week then says why its hours stay below it. Beside any other run or hike without a time none gets longer to reach the hours either.
- The distance of an easy run or hike changes with its time. Times are rounded to 5 minutes, climbing to 50 m, distances to 100 m. No workout but the long one gets less than half or more than one and a half times its usual size. What then does not fit is said in the week: "1 h 20 less than the target".
- The week says how many workouts on foot have no time, for its hours lack them; what they lack is then "up to", and so is the climbing while an own workout has none.

Own changes
- A workout that was added, changed, moved or deleted by hand in days to come is an own change. It always stays, and the others are fitted around it, without a question. Imported workouts count as own changes.
- On a day with an own run, hike or race nothing else on foot is filled in, and never a second workout of the same type. One that was only moved there does not count for this.
- "Fill this week anew" does so with the shown week, after a confirmation.

Hints
- In the week, never blocking: hours or climbing more than 15 % above the last week with a target that was not lighter, and more than four weeks in a row without a lighter one.

## Acceptance

- [x] Every week of the real plan with a typical week is filled, and its sums are near the targets or say what is missing.
- [x] Changing a target, a typical week or a key date refits the week; own changes are kept, and past days never change, and today only for time off.
- [x] Rust tests cover spreading, rounding, limits, races, days without running, own changes and both hints.

## Out of scope

- Claude: the coach will later propose changes to targets, dates and workouts, which you accept one by one; the calculation here then fits the rest.
- Easier days around a race, moving workouts by itself, changing a week because of how you feel.

## Design

- Derived from the plan screen (017).
