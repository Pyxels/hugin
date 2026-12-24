---
status: done
---

# Filling plan weeks

Hugin fills the days of a week from a typical week and fits them to the week's targets. All of it is fixed calculation, without Claude: the same input always gives the same week.

## Behaviour

Typical weeks
- A typical week has a name, such as "Build", and workouts on weekdays. One easy workout can be the long one. Each week of the plan names the typical week it uses, or none and stays as it is. A typical week holds no race.

Filling
- A week is filled when it is given a typical week, or when its targets, its typical week or a key date in it change. Only days after today are filled.
- On a race day the race is the only workout. It is entered by hand, never created and never replaced; when its date moves, it stays on its day. What was entered or changed by hand on a race day counts as the race. On days without running, runs and hikes are left out.
- The long workout takes the longest day of the week as its distance; its time grows with it, and it gets at most 100 m of climbing per km. A kept run, hike or race on foot of the user takes its place if it has at least 90 % of the longest day, a hard one all of it, or any half of it on the same day; without a time or climbing it counts with the usual one.
- Hard workouts, strength, bike and races keep their size. The hours still missing are spread over the other easy runs and hikes in proportion to their usual time, and the climbing over the easy workouts that usually have some, the long one included.
- The distance of an easy run or hike changes with its time. Times are rounded to 5 minutes, climbing to 50 m, distances to 100 m. No workout but the long one gets less than half or more than one and a half times its usual size. What then does not fit is said in the week: "1 h 20 less than the target".
- The week says how many workouts on foot have no time, for its hours lack them; what they lack is then "up to", and so is the climbing while an own workout has none.

Own changes
- A workout that was added, changed, moved or deleted by hand in days to come is an own change. If a week with own changes is to be filled again, Hugin asks each time: keep them, and fit only the others, or fill the whole week anew. Imported workouts count as own changes.
- With another typical week, kept workouts stay on their day beside the new ones.
- When a typical week changes, it asks once for all weeks concerned and says how many have own changes.
- A button fills the shown week anew, after a confirmation.

Hints
- In the week, never blocking: hours or climbing more than 15 % above the last week with a target that was not lighter, and more than four weeks in a row without a lighter one.

## Acceptance

- [x] Every week of the real plan with a typical week is filled, and its sums are near the targets or say what is missing.
- [x] Changing a target, a typical week or a key date refits the week; own changes are kept or replaced as answered, and past days and today never change.
- [x] Rust tests cover spreading, rounding, limits, races, days without running, own changes and both hints.

## Out of scope

- Claude: the coach will later propose changes to targets, dates and workouts, which you accept one by one; the calculation here then fits the rest.
- Easier days around a race, moving workouts by itself, changing a week because of how you feel.

## Design

- Derived from the plan screen (017).
