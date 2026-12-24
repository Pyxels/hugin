---
status: done
---

# Food log

Log what you eat from the built-in German food database or your own foods, and see the day's calories and macros.

## Behaviour

Foods
- BLS 4.0 is bundled as a slim table: name, kcal, protein, carbs, fat, fibre, sugar, salt per 100 g. A value the BLS does not know stays unknown.
- An own food has a name, a base (100 g, 100 ml or one portion) and the same values. Only kcal and the macros are required. It can be edited and deleted. When the search on the phone finds nothing, the form of a new one starts with the searched name.
- "My foods" on the Add food screen lists own foods and recipes together by name, with a search of its own and "New" for a food or a recipe. Plus and the row work as in the search; the pencil in the amount sheet leads to the form, which changes and deletes, the latter after asking.
- Any food can have own portions ("1 medium = 150 g").

Search
- Searches own foods and the BLS while typing, offline. Umlauts, "ae" and "ss" spellings, split words ("Hafer Flocken") and everyday words ("Nudeln", "Ei") find the right food.
- Order: logged foods with a word that is or starts with the text, or a compound that ends with it; then other foods, except prepared dishes, with it as a word or the end of a compound ("Eis", "Vanilleeis"); then logged foods with it inside a word; then the rest: basic foods, prepared dishes, and last foods with it inside a word. Raw comes before cooked.
- Without a search text the list shows recently logged foods. A log never moves a food that is already shown.

Logging
- "+" offers weight or food. Food opens "Add to <meal>", chosen by the time: breakfast until 11:00, lunch until 15:00, snacks until 17:30, then dinner. Tapping the title changes the meal. The plus on a meal card uses that meal and the day shown.
- An open Add food follows the clock with its day and meal until a meal is picked. From a meal card it keeps the day and meal of the card. A day that is not today is named.
- The centre "+" logs to today, whatever day the Food screen shows. From midnight until 4:00 it offers Yesterday and Today instead, starting with dinner of yesterday; today starts with breakfast. Adding to a meal of today on the Food screen offers both too, with Today and that meal selected; on another day there is no choice. "Log" writes to what is picked.
- Foods are collected on the plate of spec 026 and logged from there.
- Plus on a food adds its last logged amount to the plate and shows Undo. The row shows that amount and its calories ("last 40 g"); a food without one, and any in the ingredient search, shows them for 100 g or one portion ("per 100 g"). The first time, and when tapping the row, a sheet asks for the amount in grams or a portion, with the resulting calories and macros.
- A log entry keeps the values it was logged with: changing or deleting a food later does not change past days.

Food screen
- The bottom bar gets the Food tab: the day's totals, then the four meals with their entries. Arrows go to other days, not into the future.
- Tapping an entry changes its amount or meal, or deletes it. A tap on the totals shows fibre, sugar and salt: "at least 3.1 g" when a food lacks the value, "not known" when all do. An empty meal is only its name and a plus.
- An empty meal that had foods the day before the shown one offers "Same as yesterday", on a past day "Same as the day before". It adds them to the plate and opens it for that meal, with Undo.
- Targets are in their own spec.

Today
- A card with the day's calories and macros opens Food.

## Acceptance

- [x] A known food is logged in four taps from Today; everything works offline.
- [x] Rust tests cover the search with a list of everyday words and the food expected first, amounts and portions, totals with unknown values, and entries kept after a food changes.
- [x] The Settings screen or, until it exists, the Food screen credits the Max Rubner-Institut with licence and link.

## Out of scope

- Barcode, Open Food Facts, recipes, AI, targets (own specs), copying other meals than that of the day before.

## Design

- `screens/food`, `screens/add-food`, `screens/today` without the parts above. Amount sheet, own food form and "+" choice: derived.
