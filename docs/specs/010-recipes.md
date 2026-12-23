---
status: ready
---

# Recipes

Save a dish or a usual meal once and log it in one tap.

## Behaviour

- A recipe has a name, ingredients (any food except recipes, with amounts) and a number of portions. The weight of the finished dish is optional; with it, grams can be logged as well.
- Its values are the sum of its ingredients, per portion and, with a weight, per 100 g. They follow when an ingredient or the recipe changes. Days already logged do not.
- "Recipe" on the Add food screen lists the recipes and creates new ones. Recipes also appear in the search and under recent foods, and Plus logs the last amount.
- The amount sheet of a recipe has "Adjust ingredients": change amounts, remove or add a food for this entry only. "Update recipe too" saves the change to the recipe.
- A recipe entry can be opened in the log to see and adjust its ingredients later.
- A meal with at least two foods offers "Save as recipe", with one portion. The entries stay as they are; a recipe among them is added as its ingredients.
- Deleting a recipe asks for confirmation and leaves logged days alone. Deleting a food used in a recipe keeps its values in that recipe.

## Acceptance

- [ ] A recipe logs by portion and by weight, an adjusted entry leaves the recipe unchanged.
- [ ] Rust tests cover the values per portion and per 100 g, unknown values, adjusted entries, and changed or deleted ingredients.

## Out of scope

- Instructions, photos, shopping lists, importing recipes from the web.

## Design

- `screens/add-food`, `screens/food`. Recipe form and adjusting: derived.
