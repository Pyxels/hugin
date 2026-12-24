---
status: done
---

# Recipes

Save a dish or a usual meal once and add it to the plate in one tap.

## Behaviour

- A recipe has a name, ingredients (any food except recipes, with amounts) and a number of portions. The weight of the finished dish is optional; with it, grams can be logged as well.
- Its values are the sum of its ingredients, per portion and, with a weight, per 100 g. They follow when an ingredient or the recipe changes. Days already logged do not.
- A value that an ingredient lacks: the sum of the others is shown as "at least", also in the day's totals.
- "My foods" on the Add food screen (008) lists the recipes with the own foods and creates new ones. Recipes also appear in the search and under recent foods, and Plus adds the last amount to the plate.
- The amount sheet of a recipe has "Adjust ingredients": change amounts, remove or add a food for this entry only. "Update recipe too" makes only the same change in the recipe, when it is tapped and not when the plate is logged: a halved amount is halved there, a removed or added food is removed or added, all else stays.
- While ingredients are chosen, the portions of a food can only be used, not added or changed: that would change recipes at once, but not the open list.
- A recipe entry can be opened in the log to see and adjust its ingredients later, also with "Update recipe too". The change is measured from what the recipe gave when it was logged, or from the last such update. If the recipe cannot take it, only the entry is saved.
- The menu of a meal with at least two foods offers "Save as recipe", with one portion, and once saved to open the recipe. The entries stay as they are; a recipe among them is added as its ingredients.
- Deleting a recipe asks for confirmation and leaves logged days alone. Deleting a food used in a recipe keeps its values in that recipe.

## Acceptance

- [x] A recipe logs by portion and by weight, an adjusted entry leaves the recipe unchanged.
- [x] Rust tests cover the values per portion and per 100 g, unknown values, adjusted entries, and changed or deleted ingredients.

## Out of scope

- Instructions, photos, shopping lists, importing recipes from the web.

## Design

- `screens/add-food`, `screens/food`. Recipe form and adjusting: derived.
