---
status: done
---

# Meals from a photo or text

Describe or photograph a meal, check the list Claude makes of it, and add it to the plate.

## Behaviour

- "Photo or text" on the Add food screen takes a text, a photo or both. It needs the key from spec 012, and the same privacy rules and error texts apply.
- Claude returns the foods with estimated grams, German names and its own values per 100 g.
- Hugin matches each food with own foods, scanned products and the BLS and uses their values. The name has to say the same, with the same preparation and nothing added, and kcal, protein, carbs and fat each have to be near Claude's: a wrong match is worse than none. A food without such a match uses Claude's values and says "Estimated by Claude", with the warning of spec 009 if kcal and macros contradict each other.
- A list shows every food with its match, grams and kcal, and what the request cost as in spec 012. Matches can be swapped through the food search, grams changed, foods removed or added. Nothing is on the plate before "Add to plate".
- "Add to plate" adds all of them at once and can be undone as one. Once logged they are ordinary entries of the meal, so "Save as recipe" works.
- The photo is only ever in memory, and gone once the list is there or the screen closes. After a failed request text and photo stay for another try. If Android ends the app meanwhile, the screen says that the photo or the answer is lost. Leaving with something entered asks first.

## Acceptance

- [x] "Zwei Scheiben Vollkornbrot mit Gouda" and a photo of a plate each give an editable list that can be added to the plate.
- [x] Rust tests cover matching everyday foods, the fallback to Claude's values and unusable answers.

## Out of scope

- Keeping photos, chatting about the meal, advice.

## Design

- `screens/add-food`. Input and list: derived.
