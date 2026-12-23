---
status: ready
---

# Expenditure and targets

Hugin learns how many calories you burn from what you log and weigh, and proposes a calorie and macro target each week.

## Behaviour

Days that count
- A past day with at least one entry counts, unless it is marked incomplete. An empty day counts only when marked as fasted. Today never counts.
- A day below half the median of the other counted days asks once on Food whether it is incomplete. Any day can be marked or unmarked by hand.

Expenditure `E`, checked every Monday
- Window: from the day of the last weigh-in back 28 days, at most to the first food day or weigh-in. `n` days long, `c` of them count, the weigh-in day itself does not.
- `raw = mean kcal of the counted days - 7700 * trend change / n`, with the trend from spec 001.
- `new E = E + c / 28 * (raw - E)`, moved by at most 150 kcal.
- `E` is held when `n < 14`, `c < 10`, fewer than 4 of the last 7 days count, or the last weigh-in is over 7 days old.
- It starts at the average of Garmin's total calories over the last 28 days, if at least 14 exist, or at a typed number. It can be overwritten at any time.

Goal and target
- Lose 0.25 to 1 % of the trend weight per week (default 0.5, at most 1 kg), hold, or gain 0.1 to 0.5 % (default 0.25).
- `target = E + weekly change in kg * 1100`, rounded to 10. It is at most 25 % below `E` and not below 1,500 kcal, which can be lowered to 1,200. When a limit applies, the resulting rate is shown.
- Protein 1.8 g per kg trend weight (1.2 to 2.2), fat 30 % of the target but at least 0.6 g per kg, carbs the rest. Protein and fat can be edited. If they do not fit, protein gives way first, down to 1.2.
- The target is the same every day, workouts do not raise it.

Weekly proposal
- On Monday a card on Today and Food proposes the new target with the reason ("2,080 kcal, 40 less: you burn a bit less than estimated"). Accept or keep; without an answer the old target stays. A held `E` proposes nothing.
- Each accepted target applies from that day, past days keep theirs.

Screens
- Food and Today show the target, what is left and the macro targets as designed. Over the target the bar is full and says "120 over".
- Tapping the totals on Food opens the targets screen: goal, target, macros, `E` with its course over time, and its state: "Start estimate", "Learning, 6 of 10 days logged", "Paused: no weight for 7 days".
- For four weeks after a goal change it says that water weight can shift the estimate.

## Acceptance

- [ ] Setting a goal shows targets on Food and Today at once; a Monday proposal can be accepted and declined.
- [ ] Rust tests cover the formula with a worked example, each hold rule, the cap, incomplete and fasted days, every limit, macros that do not fit, and past targets.

## Out of scope

- Targets per weekday, macro cycling, reminders to log.

## Design

- `screens/today`, `screens/food`. Targets screen, proposal and incomplete question: derived.
