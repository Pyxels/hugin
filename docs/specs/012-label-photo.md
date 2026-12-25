---
status: done
---

# Photograph a label

Claude reads the nutrition table of a package and fills in the own-food form.

## Behaviour

- Settings gets a Claude section: three steps to a key with a link to the page of the keys, API key, checked on saving, stored encrypted and never shown again, remove key, and under "Advanced", closed until tapped, the model (Sonnet 5.6 as default, Opus 5.6 or Haiku 5.5). Without a key the photo buttons say what Claude does and lead there; "Advanced" is hidden, and the costs while there are none.
- Before the steps to a key, one list says what goes to Claude, when, and what never does, for food and the coach (022) alike, and is agreed to once. Settings and the menu of the coach show it again. Who agreed to only a part is asked again before anything else is sent, and the core refuses it until then.
- "Photograph label" is on the own-food form, also when a barcode was not found or a product is corrected.
- The photo is scaled down, stripped of its metadata and sent to the Claude API with nothing about the user. It is only ever in memory, and gone when the form closes or Android ends the app; the form then says so.
- Claude returns name, base, serving and the values of the form. What it cannot read stays empty. What the user typed stays, also the name of a product; if that is for another base, the label fills in nothing until a tap replaces all values or the user picks the label's base. The serving becomes a portion. Everything can be edited, and nothing is saved without Save.
- When kcal and macros contradict each other, the form shows the warning from spec 009.
- Offline, key rejected, no credit, too many requests, no table found and an unusable answer have their own texts. The photo can be sent again, and typing always works.
- Settings shows about what Claude cost this month and in total, in dollars by the token counts and list prices, and the form what the photo cost. Answers that failed count too.

## Acceptance

- [x] A German label fills the form; the values match the package.
- [x] Neither key nor photo appears in a log or the export.
- [x] Rust tests cover reading the answer: complete, with gaps, refused, cut off, invalid.

## Out of scope

- Meals (013), reading labels without the internet.

## Design

- Button, Settings section and states: derived. Camera: as in spec 009.
