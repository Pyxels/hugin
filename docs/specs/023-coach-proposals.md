---
status: done
---

# Changes proposed by the coach

The coach can propose changes to the plan and the calorie goal in its answer. Each one is a card with Accept, and nothing changes without it.

## Behaviour

What it can propose
- Plan: a week's targets, phase, note and marks, its typical week, a typical week itself, a workout to add, change, move or delete, and a key date, a race with its size. Only for today and later.
- Calorie goal: lose, hold or gain, and the rate, within the limits of spec 011.
- Everything else, such as habits, it can only talk about.

Cards
- A card shows what is now and what would be, such as "Sat 8 May: 24 km, now 28 km", with the reason in one sentence. What the coach proposes comes first. Below it is what follows, such as workouts that are filled anew, with the sums of the week and the hints of 018 as they would be afterwards. A long card opens for the rest and says how many more changes that is.
- Accept and decline are per card. Cards that only make sense together, such as moving two workouts, are one card.
- Hugin checks each proposal like something typed by hand. One that breaks a rule is not shown as a card; Claude is told why and can correct it once.
- If what it changes was changed meanwhile, the card says that it no longer fits and cannot be accepted.
- An accepted card can be taken back, after a question, until what it changed is changed again, done or over. Cards of old conversations keep saying what was decided.

Afterwards
- An accepted workout counts as changed by hand (018). Accepted targets, typical weeks and dates fill the week by the rules of 018, and adapting (020) and calories for training (021) follow as with any change.
- With the next question the coach learns which cards were accepted, declined or taken back.

## Acceptance

- [x] "I only have six hours this week" leads to cards that fit the week to it, and accepting them changes the plan as shown.
- [x] Accepting, declining and taking back work for each kind of change, also after the app was closed.
- [x] A proposal for a past day, beyond a limit, or for something changed meanwhile never changes anything.
- [x] Rust tests cover reading and checking each kind of proposal, the outdated ones and taking back.

## Out of scope

- Accepting all at once, changes without asking, proposals for habits, macros and higher days.

## Design

- Derived from the proposal card of 011. `coach` keeps the cards; `bridge` hands an accepted one to its module.
