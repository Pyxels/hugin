---
status: in-progress
---

# Dishes from the plate, amounts in the search

Cook for several without a form, and type the amount together with the food.

## Behaviour

Dish
- From 2 foods on, the plate asks "Cooked for more than one?": 1 to 6 portions and how many you eat. The foods become one dish, foods added later stay beside it.
- Its name is the two largest foods by kcal, each up to the first comma or bracket, "A mit B", and can be changed. It unfolds its foods, "Weight of the pot", with which grams can be eaten, and "Not a dish", which brings the single foods back.
- It is saved as a recipe (010) when the plate is logged, not before; undoing the log removes it again, unless it is used elsewhere or was edited: then logging the dish again uses it. The same dish cooked again, by name and foods, gives its recipe the newest amounts; one that was edited stays beside the new one. Afterwards it is one of the last meals. Portions are never counted, and nothing says that some are left.
- The recipe form stays for editing and for "New" in My foods.

Search with an amount
- One number at the start or end, with comma or point, with or without a space: "150 lachs", "lachs 0,2 kg". Units g, kg, ml, l, and a portion the food has, "2 Stück".
- Without a unit, up to 12 means portions, and a food without one shows its last amount; more means g or ml. "1.000 g" is a thousand, "0.250 kg" a quarter. A number before "%" is no amount. Foods whose name contains the whole text come first, with their last amount.
- The amount that plus adds stands in bold. Meals with a matching food come first, with their own amounts, then the foods.

Claude's list
- A tap on a name opens the food search, the amount stays. "Estimated by Claude" stands only on foods without a match, also on the plate and in the logged meal. The request and its format stay as they are.

## Acceptance

- [ ] Screens 21 to 34 and 71 to 73 are there with made-up data, also at 360 dp and a font of 200 %.
- [x] A new dish of five foods takes 11 taps besides typing.
- [x] Rust tests cover the search text as a table with units, portions, "%" and names with numbers, the values of a dish per portion and by weight, unknown values, its name, and log, undo and log again.

## Out of scope

- Counting leftovers, reading several foods from one line.

## Design

- `screens/food/`.
