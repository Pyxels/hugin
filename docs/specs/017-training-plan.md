---
status: done
---

# Training plan

Keep the whole training plan in Hugin: weeks with goals, the workouts of each day, and the dates everything leads to.

The screens are those of 028.

## Behaviour

Plan
- One plan, made of weeks from Monday to Sunday. Weeks can be added at the end and removed, with their workouts; one removed in between can be put back.
- A week has hours on foot, climbing in metres, its longest day in km, a phase name and a note; each may be missing. It can be marked as a big week and as an easy week.
- A workout has a day, a type (run, hike, touring, bike, strength, rest, other), easy or hard, and optionally a time, distance, climbing and a note. A day can have several.
- A date has a name, a first and last day, a note and one of three kinds: race, time off, or only a note. A race also has a sport and its size, and is the workout of its first day (027).
- Runs, hikes and races on foot count towards the hours. Climbing also counts touring.
- A week whose runs and hikes do not all have a time is measured in km if they all have a distance, with its goal for the hours beside it. No time is guessed.
- A sum that lacks a run is never shown or compared as the whole: it says "at least", or is left out.
- Past days can be edited too.

Import
- Settings, "Your data", imports a plan from a JSON file. It says how many weeks, workouts and dates the file has and asks before it replaces the plan. A faulty file changes nothing and names what is wrong.
- The format is described in `docs/plan-format.md`. The plan is part of the normal export.

## Acceptance

- [x] The real plan is imported and shows all its weeks, goals, notes and dates.
- [x] Weeks, workouts and dates can be added, changed, moved and deleted, also across a year change.
- [x] No plan, a week without workouts, and the time before and after the plan show something sensible.
- [x] Rust tests cover the sums of a week, reading the file with its errors, and which workout and race the card shows.

## Out of scope

- Filling weeks (018). Comparing with what was done, readiness, the calorie suggestion and the coach: later specs. Several plans, sending workouts to the watch, reminders.

## Design

- 028.
