---
status: done
---

# Plate

Collect the foods of a meal first, see what they add up to, and log them together.

## Behaviour

Collecting
- Every way of adding food puts it on the plate instead of logging it: plus in the lists, the amount sheet, barcode, my foods, label photo and the list of an AI meal. Their buttons say "Add to plate".
- "Same as yesterday" of an empty meal (008) adds the foods as they were logged: with their amounts, adjusted ingredients and values, also if a food was changed or deleted since. It is not offered while the plate holds foods it added for that meal, or that came back from it by undoing "Log".
- There is one plate. It has no meal of its own: "Log" writes to the day and meal in the title of Add food, also after these were changed. The title of the opened plate, "Plate for Lunch", offers the same choice of day and meal. A choice in one holds in the other, and the button follows it: "Log to Lunch".
- A row with a food on the plate shows it. Plus on the same food again adds another entry.
- Adding a food clears the search and leaves the field ready for the next one.
- While the search has text, the ways to a food (barcode, photo or text, my foods) make room for the results. "No food found" offers "New food", which takes the text as its name.

Bar
- With something on the plate, a bar at the bottom of Add food and My foods shows "3 foods on the plate", their calories and "Log". It stays above the keyboard, and shows only the calories and "Log" where a large font leaves little room.
- Tapping it opens the plate. At the top, visible while the list scrolls, is its total: calories, macros and what is left of the day's target after it. Below is each food with amount and calories. An amount can be changed and a food removed, with Undo. "Clear" asks first.

Logging
- "Log" writes all foods as ordinary entries at once, closes Add food and shows one Undo, which puts them back on the plate. The message names the meal, and the day if it is not today.
- Only then do they count in the day, in recent foods and as last amounts.

Leaving
- The plate stays when Add food or the app is closed. Food and Today then show "3 foods on the plate, not logged yet" above the other cards about food, which opens it. So does "Still open" in the evening check-in of that day.
- A food changed or deleted meanwhile keeps the values it was put on the plate with.

## Acceptance

- [x] A meal of a scanned, a searched and an own food is collected, changed and logged with one tap; undoing it brings the plate back.
- [x] The plate survives leaving, a kill and a restart, and is in the export.
- [x] Day totals, targets, recent foods and last amounts ignore the plate until it is logged.
- [x] Rust tests cover the totals with unknown values, logging and undoing as one, foods changed or deleted meanwhile, and repeating a meal.

## Out of scope

- Several plates, planning meals ahead, saving the plate as a recipe (possible from the logged meal).

## Design

- Derived from `screens/add-food` and the list of the AI meal (013).
