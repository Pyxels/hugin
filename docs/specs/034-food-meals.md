---
status: in-progress
---

# Food by meals

Food offers your last different meals. One tap puts one on the plate, one more logs it. It changes the Food screen of 008 and the plate of 026.

## Behaviour

Food, from the top
- Totals: kcal left, macros left, what a training day adds. On a day 10 % or more over: "82 kcal a day over this week. Tomorrow stays 2,730", the average of the finished days and today, never what is left of the week. Beyond the target bars are grey, never red.
- The open meal, or the plate in its place. Open is the meal of the clock (008) while nothing is logged to it; after logging none is, until the next one's turn.
- All other meals as lines that unfold; empty ones have a plus. The meal logged to last stands unfolded, unless a plate stands there. Unfolded: each food opens its amount; "Food", "Move" to another day or meal with Undo, and a menu with "Save as recipe" and "Delete meal", which asks.
- The pace of the weight, which opens Food and weight (036).
- A past day says "eaten", has no open meal, and carries the question about gaps (011). Food of today only links to it.

Last meals
- The same meal is the same set of foods, whatever the amounts, compared by the foods with at least 10 % of its kcal, a dish by its ingredients. It is offered as it was logged the last time, also if a food was changed or deleted since.
- The last 60 days, newest first, each once: 3 on Food, 2 in Add food with "All", 1 on Today and in "+". Never sorted or left out by what fits; each says what it leaves or how far over it is, with a plate for another meal taken off.
- Snacks are offered as single foods with their last amount. A lunch or dinner with a recipe is offered at both. Too few meals are filled up with the last single foods.
- It replaces the button "Same as yesterday".

Plate
- It has one day and one meal, set by its first food and changed in its title. They do not follow the clock: later it says "Plate for Breakfast", or once the day has ended (030) "Plate for Dinner, yesterday".
- Food shows it as a card, Today and "+" as a row with "Log" in place of the offer, Add food and My foods as the bar.
- Adding for another meal while it waits asks "Log it to Breakfast" or "Move it to Lunch", then adds the food. Tapping outside changes nothing.
- Every bar and the ring of Today show the plate in a lighter tone, with words: "55 left after the plate".

## Acceptance

- [ ] Screens 01 to 16, 24, 40, 41, 60 to 63 and 70 are there with made-up data, also at 360 dp and a font of 200 %.
- [ ] Yesterday's breakfast takes 2 taps on Today and 3 through Food or "+"; correcting the last meal 3.
- [x] Food, Today, "+", Add food and My foods always show the same plate.
- [x] No goal, no key, offline and the first days each show something sensible.
- [x] Rust tests cover what counts as the same meal, the order and 60 days, changed and deleted foods, the plate's day and meal over 4:00, moving a meal and back, and the average of the week.

## Out of scope

- Several plates, planning ahead, suggestions of foods never eaten.

## Design

- `screens/food/`. Tones of the plate: kcal #87BBB7, protein #99E3D4, carbs #FBC7AC, fat #A8CBF3, beyond the target #B7C1BC.
