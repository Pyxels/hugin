---
status: in-progress
---

# Food and weight

See on one page whether you lose at the pace you want, how the week went, and why the calorie target is what it is. It replaces the targets screen of 011.

## Behaviour

Page, opened from the pace on Food, the weight card on Today and Settings
- Goal: the pace against it. The pace is the change of the trend over the last 28 days as kg a week, from 14 days with a weigh-in on, before that "No pace yet". Within 0.1 kg it is "As planned". Today and the weight page use it too, instead of 7 days. The pencil shows what follows before saving.
- Week: eaten as columns against each day's own target, and its average against the average target of the same days, for finished and logged days. Days without food or marked as incomplete are dashed and count nowhere. Below, on the same days, weigh-ins, trend and the goal as a line from Monday's trend. A tap opens the day in Food. On Mondays it opens with the week before. It never shows a sum or what is left of the week.
- Calorie target: what you burn, less for the goal, is what to eat, with the reason of the last change. Below are changes, protein and fat, calories follow training, higher days, never below, and all weigh-ins, which is the weight page of 001.

Monday's question
- It stands only on Today, right above food, until answered or the week ends: the new target with eaten a day, lost a week and burned a day, and the days they come from. So does the question of 021.
- Each question is stored with its numbers and the answer, also when the target was kept, and stands under "Changes". Changes from before show their date and target.

## Acceptance

- [ ] Screens 50 to 55, 64 and 74 are there with made-up data, also at 360 dp and a font of 200 %.
- [ ] The three numbers of a question lead to its target by the formula of 011, limits included, and agree with "Changes" later.
- [ ] Everything the targets screen could do is still possible, and the formula of 011 gives the same results as before.
- [ ] Stored questions are in the export, and an update keeps all targets.
- [ ] Rust tests cover the pace with gaps and too few days, averages with missing and incomplete days, higher and training days, and the numbers of a question held by a limit.

## Out of scope

- Moving calories between days, a forecast for a goal weight.

## Design

- `screens/food/` 50 to 55, 64, 74.
