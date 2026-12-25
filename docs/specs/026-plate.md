---
status: done
---

# Plate

Collect the foods of a meal first, see what they add up to, and log them together.

## Behaviour

The plate belongs to one day and meal since 034, a dish on it is in 035. Here is what holds for both.

Collecting
- Every way of adding food puts it on the plate instead of logging it: plus in the lists, the amount sheet, barcode, my foods, label photo and the list of an AI meal. Their buttons say "Add to plate".
- There is one plate. A row with a food on the plate shows it. Plus on the same food again adds another entry.
- Adding a food clears the search and leaves the field ready for the next one.
- An amount can be changed and a food removed, with Undo. "Clear" asks first.

Logging
- "Log" writes all foods as ordinary entries at once, closes Add food and shows one Undo, which puts them back on the plate. The message names the meal, and the day if it is not today.
- Only then do they count in the day, in recent foods and as last amounts.

Leaving
- The plate stays when Add food or the app is closed. "Still open" in the evening check-in of that day shows it too.
- A food changed or deleted meanwhile keeps the values it was put on the plate with.

## Acceptance

- [x] A meal of a scanned, a searched and an own food is collected, changed and logged with one tap; undoing it brings the plate back.
- [x] The plate survives leaving, a kill and a restart, and is in the export.
- [x] Day totals, targets, recent foods and last amounts ignore the plate until it is logged.
- [x] Rust tests cover the totals with unknown values, logging and undoing as one, and foods changed or deleted meanwhile.

## Out of scope

- Several plates, planning meals ahead, saving the plate as a recipe (possible from the logged meal).

## Design

- `screens/food/`.
