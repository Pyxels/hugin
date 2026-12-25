---
status: done
---

# Expenditure and targets

Hugin learns how many calories you burn from what you log and weigh, and proposes a calorie and macro target each week.

## Behaviour

Days that count
- A past day with at least one entry counts, unless it is marked incomplete. An empty day counts only when marked as fasted. Today never counts.
- A day below half the median of the other counted days asks once on Food whether it is incomplete, for the last 28 days. It asks only once there is a goal, one day at a time, and a tap on the question opens the day. Any past day can be marked or unmarked by hand below its meals: as incomplete, or as fasted when it is empty.

Expenditure `E`, checked every Monday
- Window: from the day of the last weigh-in back 28 days, at most to the first food day or weigh-in. `n` days long, `c` of them count, the weigh-in day itself does not.
- `raw = mean kcal of the counted days - 7700 * trend change / n`, with the trend from spec 001.
- `new E = E + c / 28 * (raw - E)`, moved by at most 150 kcal.
- `E` is held when `n < 14`, `c < 10`, fewer than 4 of the last 7 days count, or the last weigh-in is over 7 days old.
- Each Monday uses only what is known of the days before it. Missed Mondays are checked in order when the app opens, as if it had been opened on each, also after an import. A Monday that changed `E` is never checked again: later corrections count from the next one. A held Monday is checked again until a later change of `E`.
- It starts at the average of Garmin's total calories over the last 28 days, if there are at least 14 (yesterday counts once the watch has uploaded it to its end), or at a typed number. It can be overwritten at any time, and the target follows at once. It stays between 1,000 and 6,000 kcal.

Goal and calorie target
- The screens call the aim for the weight "Goal", the number of calories "Calorie target" and its floor "Never below".
- Lose 0.25 to 1 % of the trend weight per week (default 0.5, at most 1 kg), hold, or gain 0.1 to 0.5 % (default 0.25).
- `target = E + weekly change in kg * 1100`, rounded to 10. It is at most 25 % below `E` and not below 1,500 kcal, which can be lowered to 1,200. When a limit applies, the resulting rate is shown.
- The goal is chosen in percent and shown as what that is at the trend weight of the day: "Lose 0.4 kg a week", smaller below "0.5 % of your weight". The rate of the current calorie target is added only when it is another one, by a limit or by the 50 kcal that make a proposal; Settings then shows it instead of the goal. The sheet shows kg to 0.01, everything else to 0.1, or to 0.01 where that would be 0.
- Protein 1.8 g per kg trend weight (1.2 to 2.2), fat 30 % of the target but at least 0.6 g per kg, carbs the rest. Protein and fat (20 to 50 %) can be edited. If they do not fit, protein gives way first, down to 1.2, then fat, and the targets screen says which and to what.
- Workouts do not raise the target, except by an accepted suggestion (021).

Higher days
- Off by default. One to three weekdays can be marked, such as Saturday and Sunday, with 5 to 50 % more (default 20).
- The other days give up the same amount, so the week's total stays: with `k` marked days and `p` more, `high = target * (1 + p)` and `low = target * (7 - k * (1 + p)) / (7 - k)`, each rounded to 10.
- The floor holds for the low days. If they would go below it, `p` is reduced and the possible value is shown.
- Protein is the same every day, carbs and fat move in proportion.
- The targets screen shows the seven days as bars once there are higher ones. A change applies from today, past days keep theirs.

Weekly proposal
- On Monday a card on Today and the targets screen proposes the new target with the reason ("2,080 kcal, 60 less: you burn less than estimated", or that the weight has changed). Accept or keep; without an answer the old target stays and the proposal ends with the week. A held `E` proposes nothing, nor does a target less than 50 kcal from the current one; `E` still moves, so small changes add up.
- Changing macros or higher days does not accept a proposal; a new goal, floor or typed `E` replaces it.
- Each accepted target applies from that day, past days keep theirs.

Screens
- Food and Today show the target, what is left and the macro targets as designed. Over the target the bar is full and says "120 over".
- Without a goal both look as before, with a "Set a goal" button. Days before the first goal show no target.
- "Change calorie target" on the totals of Food opens the targets screen, as does Settings: goal, target, macros, higher days, and `E` with its course over time and where it comes from: "Start estimate" or "Learned". Each card opens a sheet that shows what a change leads to before it is saved.
- The state of `E` is the first that applies: "Paused: no weight logged yet", "Paused: no weight for 7 days", "Learning, your food and weight go back 9 of 14 days", "Learning, 6 of 10 days logged", "Paused: 2 of the last 7 days logged, 4 are needed", "Up to date, checked every Monday".
- Before the first goal the targets screen asks for a weight and `E`, then for the goal.
- For four weeks after a goal change it says that water weight can shift the estimate.

## Acceptance

- [x] Setting a goal shows targets on Food and Today at once; a Monday proposal can be accepted and declined.
- [x] Rust tests cover the formula with a worked example, each hold rule, the cap, incomplete and fasted days, every limit, higher days and their floor, macros that do not fit, and past targets.

## Out of scope

- A target of its own for each weekday, moving leftover calories to other days, reminders to log.

## Design

- `screens/today`, `screens/food`. Targets screen, proposal and incomplete question: derived.
